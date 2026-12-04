//! Reading directories and drives.

use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use vexlore_core::{Entry, EntryKind};

/// Lists the immediate children of `path`.
///
/// Entries that cannot be read (for example, a file deleted during the scan)
/// are skipped and logged, so one bad item never fails the whole folder.
pub fn list_dir(path: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in fs::read_dir(path)? {
        let item = match item {
            Ok(item) => item,
            Err(err) => {
                tracing::warn!(folder = %path.display(), error = %err, "skipped unreadable item");
                continue;
            }
        };
        let name = item.file_name().to_string_lossy().into_owned();
        let metadata = match item.metadata() {
            Ok(metadata) => metadata,
            Err(err) => {
                tracing::warn!(item = %item.path().display(), error = %err, "no metadata");
                continue;
            }
        };
        let file_type = item.file_type().ok();
        let kind = match file_type {
            Some(ft) if ft.is_symlink() => EntryKind::Symlink,
            Some(ft) if ft.is_dir() => EntryKind::Directory,
            _ => EntryKind::File,
        };
        entries.push(entry_from(item.path(), name, kind, &metadata));
    }
    Ok(entries)
}

/// Builds an [`Entry`] from already-fetched metadata, used by directory walkers.
#[must_use]
pub fn build_entry(path: PathBuf, name: String, metadata: &Metadata) -> Entry {
    let kind = if metadata.is_symlink() {
        EntryKind::Symlink
    } else if metadata.is_dir() {
        EntryKind::Directory
    } else {
        EntryKind::File
    };
    entry_from(path, name, kind, metadata)
}

fn entry_from(path: PathBuf, name: String, kind: EntryKind, metadata: &Metadata) -> Entry {
    let hidden = is_hidden(&name, metadata);
    Entry {
        name,
        path,
        kind,
        size: if kind == EntryKind::Directory { 0 } else { metadata.len() },
        modified: metadata.modified().ok().or(None::<SystemTime>),
        hidden,
    }
}

/// Hidden means the dot-prefix convention or the Windows Hidden/System attributes.
#[must_use]
pub fn is_hidden(name: &str, metadata: &Metadata) -> bool {
    if name.starts_with('.') {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
        let attributes = metadata.file_attributes();
        attributes & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = metadata;
        false
    }
}

/// Returns every drive that currently exists. Disconnected drives are omitted.
///
/// This probes each letter, so it can be slow for unresponsive network drives.
/// Call it from a background thread.
#[must_use]
pub fn list_drives() -> Vec<Entry> {
    #[cfg(windows)]
    {
        ('A'..='Z')
            .filter_map(|letter| {
                let root = PathBuf::from(format!("{letter}:\\"));
                let metadata = fs::metadata(&root).ok()?;
                Some(Entry {
                    name: format!("{letter}:"),
                    path: root,
                    kind: EntryKind::Drive,
                    size: 0,
                    modified: metadata.modified().ok(),
                    hidden: false,
                })
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec![Entry {
            name: "/".to_owned(),
            path: PathBuf::from("/"),
            kind: EntryKind::Drive,
            size: 0,
            modified: None,
            hidden: false,
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_files_and_folders() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(dir.path().join("a.txt"), b"hello").expect("write");
        fs::create_dir(dir.path().join("sub")).expect("mkdir");

        let mut entries = list_dir(dir.path()).expect("list");
        entries.sort_by(|a, b| a.name.cmp(&b.name));

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "a.txt");
        assert_eq!(entries[0].size, 5);
        assert_eq!(entries[0].kind, EntryKind::File);
        assert_eq!(entries[1].kind, EntryKind::Directory);
    }

    #[test]
    fn dot_files_are_hidden() {
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(dir.path().join(".env"), b"x").expect("write");
        let entries = list_dir(dir.path()).expect("list");
        assert!(entries[0].hidden);
    }

    #[test]
    fn missing_folder_is_not_found() {
        let dir = tempfile::tempdir().expect("temp dir");
        let err = list_dir(&dir.path().join("missing")).expect_err("should fail");
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }
}
