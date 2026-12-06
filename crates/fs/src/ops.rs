//! File operations: create, rename, copy, move and delete.
//!
//! Design rules:
//! * Nothing is overwritten. Name clashes produce `name (2).ext` style names.
//! * A folder is never copied or moved into itself.
//! * Delete goes to the Recycle Bin, never straight to permanent deletion.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;
use vexlore_core::name::{NameError, validate_name};

/// Errors from file operations. Each variant carries enough context to explain the failure.
#[derive(Debug, Error)]
pub enum OpError {
    #[error("{0}")]
    InvalidName(#[from] NameError),
    #[error("A folder cannot be placed inside itself: {0}")]
    IntoItself(PathBuf),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Moving to the Recycle Bin failed: {0}")]
    Trash(String),
}

impl OpError {
    /// Shortcut for wrapping an `io::Error` with the path it happened on.
    pub(crate) fn io(path: &Path) -> impl FnOnce(io::Error) -> Self + '_ {
        move |source| Self::Io { path: path.to_path_buf(), source }
    }

    /// The underlying I/O error, when there is one.
    #[must_use]
    pub fn io_error(&self) -> Option<&io::Error> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Creates a new folder named `base` (or `base (2)`, ...) inside `parent`.
pub fn create_folder(parent: &Path, base: &str) -> Result<PathBuf, OpError> {
    validate_name(base)?;
    let target = unique_destination(parent, base);
    fs::create_dir(&target).map_err(OpError::io(&target))?;
    Ok(target)
}

/// Renames `path` to `new_name` in the same folder. Refuses to overwrite.
pub fn rename(path: &Path, new_name: &str) -> Result<PathBuf, OpError> {
    validate_name(new_name)?;
    let Some(parent) = path.parent() else {
        return Err(OpError::Io {
            path: path.to_path_buf(),
            source: io::Error::new(io::ErrorKind::InvalidInput, "item has no parent folder"),
        });
    };
    let target = parent.join(new_name);
    if target == path {
        return Ok(target);
    }
    if target.exists() {
        return Err(OpError::Io {
            path: target,
            source: io::Error::from(io::ErrorKind::AlreadyExists),
        });
    }
    fs::rename(path, &target).map_err(OpError::io(path))?;
    Ok(target)
}

/// Copies `source` (file or folder tree) into `dest_dir`. Returns the new path.
pub fn copy_into(source: &Path, dest_dir: &Path) -> Result<PathBuf, OpError> {
    guard_not_into_itself(source, dest_dir)?;
    let name = file_name_of(source)?;
    let target = unique_destination(dest_dir, &name);
    copy_recursive(source, &target)?;
    Ok(target)
}

/// Moves `source` into `dest_dir`. Falls back to copy-then-delete across drives.
pub fn move_into(source: &Path, dest_dir: &Path) -> Result<PathBuf, OpError> {
    guard_not_into_itself(source, dest_dir)?;
    let name = file_name_of(source)?;
    let target = unique_destination(dest_dir, &name);
    if fs::rename(source, &target).is_ok() {
        return Ok(target);
    }
    copy_recursive(source, &target)?;
    remove_any(source)?;
    Ok(target)
}

/// Sends `path` to the Recycle Bin.
pub fn move_to_trash(path: &Path) -> Result<(), OpError> {
    trash::delete(path).map_err(|err| OpError::Trash(err.to_string()))
}

/// A Recycle Bin entry remembered so the delete can be undone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashedItem {
    pub id: std::ffi::OsString,
    pub name: std::ffi::OsString,
    pub original_parent: PathBuf,
    pub time_deleted: i64,
}

impl TrashedItem {
    #[must_use]
    pub fn original_path(&self) -> PathBuf {
        self.original_parent.join(&self.name)
    }
}

impl From<trash::TrashItem> for TrashedItem {
    fn from(item: trash::TrashItem) -> Self {
        Self {
            id: item.id,
            name: item.name,
            original_parent: item.original_parent,
            time_deleted: item.time_deleted,
        }
    }
}

impl From<&TrashedItem> for trash::TrashItem {
    fn from(item: &TrashedItem) -> Self {
        Self {
            id: item.id.clone(),
            name: item.name.clone(),
            original_parent: item.original_parent.clone(),
            time_deleted: item.time_deleted,
        }
    }
}

/// Sends several paths to the Recycle Bin and returns the entries needed to
/// restore them. Listing the bin after the delete is how the `trash` crate
/// exposes item identifiers; matching by original path avoids picking up older
/// deletions.
pub fn trash_paths(paths: &[PathBuf]) -> Result<Vec<TrashedItem>, OpError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
        .saturating_sub(2);
    for path in paths {
        move_to_trash(path)?;
    }
    let wanted: std::collections::BTreeSet<String> =
        paths.iter().map(|path| path.to_string_lossy().to_lowercase()).collect();
    match trash::os_limited::list() {
        Ok(items) => Ok(items
            .into_iter()
            .filter(|item| {
                item.time_deleted >= before
                    && wanted.contains(&item.original_path().to_string_lossy().to_lowercase())
            })
            .map(TrashedItem::from)
            .collect()),
        Err(err) => {
            tracing::warn!(error = %err, "deleted items could not be listed in the Recycle Bin");
            Ok(Vec::new())
        }
    }
}

/// Restores items previously returned by [`trash_paths`].
pub fn restore_trashed(items: &[TrashedItem]) -> Result<(), OpError> {
    let items: Vec<trash::TrashItem> = items.iter().map(trash::TrashItem::from).collect();
    trash::os_limited::restore_all(items).map_err(|err| OpError::Trash(err.to_string()))
}

/// Moves `source` to an exact target path, falling back to copy + delete across
/// drives. Used by undo, which must restore the original name exactly.
pub fn move_to(source: &Path, target: &Path) -> Result<(), OpError> {
    if target == source {
        return Ok(());
    }
    if target.exists() {
        return Err(OpError::Io {
            path: target.to_path_buf(),
            source: io::Error::from(io::ErrorKind::AlreadyExists),
        });
    }
    if source.is_dir() && target.starts_with(source) {
        return Err(OpError::IntoItself(source.to_path_buf()));
    }
    if fs::rename(source, target).is_ok() {
        return Ok(());
    }
    copy_recursive(source, target)?;
    remove_any(source)
}

/// Returns `dir/name` if free, otherwise `dir/name (2)`, `dir/name (3)`, ...
/// Extensions are preserved: `photo.png` becomes `photo (2).png`.
#[must_use]
pub fn unique_destination(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(name);
    let stem =
        path.file_stem().map_or_else(|| name.to_owned(), |s| s.to_string_lossy().into_owned());
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy()));
    (2u32..10_000)
        .map(|n| dir.join(format!("{stem} ({n}){}", ext.as_deref().unwrap_or(""))))
        .find(|p| !p.exists())
        .unwrap_or(candidate)
}

fn file_name_of(path: &Path) -> Result<String, OpError> {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| OpError::Io {
        path: path.to_path_buf(),
        source: io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"),
    })
}

fn guard_not_into_itself(source: &Path, dest_dir: &Path) -> Result<(), OpError> {
    let is_dir = source.is_dir();
    if is_dir && dest_dir.starts_with(source) {
        return Err(OpError::IntoItself(source.to_path_buf()));
    }
    Ok(())
}

fn copy_recursive(source: &Path, target: &Path) -> Result<(), OpError> {
    if source.is_dir() {
        fs::create_dir(target).map_err(OpError::io(target))?;
        for child in fs::read_dir(source).map_err(OpError::io(source))? {
            let child = child.map_err(OpError::io(source))?;
            copy_recursive(&child.path(), &target.join(child.file_name()))?;
        }
    } else {
        fs::copy(source, target).map_err(OpError::io(source))?;
    }
    Ok(())
}

fn remove_any(path: &Path) -> Result<(), OpError> {
    let result = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
    result.map_err(OpError::io(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_destination_keeps_extension() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(dir.path().join("photo.png"), b"x").expect("write");
        let next = unique_destination(dir.path(), "photo.png");
        assert_eq!(next.file_name().unwrap(), "photo (2).png");
    }

    #[test]
    fn create_folder_never_overwrites() {
        let dir = tempfile::tempdir().expect("temp dir");
        let first = create_folder(dir.path(), "New folder").expect("first");
        let second = create_folder(dir.path(), "New folder").expect("second");
        assert_ne!(first, second);
        assert!(second.is_dir());
    }

    #[test]
    fn rename_refuses_existing_target() {
        let dir = tempfile::tempdir().expect("temp dir");
        let a = dir.path().join("a.txt");
        fs::write(&a, b"a").expect("write");
        fs::write(dir.path().join("b.txt"), b"b").expect("write");
        let err = rename(&a, "b.txt").expect_err("must refuse");
        assert_eq!(err.io_error().map(io::Error::kind), Some(io::ErrorKind::AlreadyExists));
    }

    #[test]
    fn rename_rejects_invalid_names_before_touching_disk() {
        let dir = tempfile::tempdir().expect("temp dir");
        let a = dir.path().join("a.txt");
        fs::write(&a, b"a").expect("write");
        assert!(matches!(rename(&a, "bad:name"), Err(OpError::InvalidName(_))));
        assert!(a.exists());
    }

    #[test]
    fn copies_folder_trees() {
        let src_root = tempfile::tempdir().expect("temp dir");
        let dest = tempfile::tempdir().expect("temp dir");
        let src = src_root.path().join("tree");
        fs::create_dir_all(src.join("inner")).expect("mkdir");
        fs::write(src.join("inner").join("f.txt"), b"data").expect("write");

        let copied = copy_into(&src, dest.path()).expect("copy");
        assert_eq!(fs::read(copied.join("inner").join("f.txt")).expect("read"), b"data");
    }

    #[test]
    fn refuses_to_move_folder_into_itself() {
        let dir = tempfile::tempdir().expect("temp dir");
        let src = dir.path().join("parent");
        let child = src.join("child");
        fs::create_dir_all(&child).expect("mkdir");
        assert!(matches!(move_into(&src, &child), Err(OpError::IntoItself(_))));
    }

    #[test]
    fn move_to_restores_an_exact_path() {
        let dir = tempfile::tempdir().expect("temp dir");
        let source = dir.path().join("renamed.txt");
        let target = dir.path().join("original.txt");
        fs::write(&source, b"data").expect("write");
        move_to(&source, &target).expect("move");
        assert!(!source.exists());
        assert_eq!(fs::read(&target).expect("read"), b"data");
    }

    #[test]
    fn move_to_refuses_to_overwrite() {
        let dir = tempfile::tempdir().expect("temp dir");
        let source = dir.path().join("a.txt");
        let target = dir.path().join("b.txt");
        fs::write(&source, b"a").expect("write");
        fs::write(&target, b"b").expect("write");
        let err = move_to(&source, &target).expect_err("must refuse");
        assert_eq!(err.io_error().map(io::Error::kind), Some(io::ErrorKind::AlreadyExists));
        assert_eq!(fs::read(&target).expect("read"), b"b");
    }
}
