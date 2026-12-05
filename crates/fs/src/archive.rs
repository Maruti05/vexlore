//! ZIP compression ("Compress to ZIP file").
//!
//! The archive is written next to the selected items. Existing archives are
//! never overwritten: `unique_destination` picks `name (2).zip` instead.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::ops::{OpError, unique_destination};

/// Compresses `items` into a new `.zip` in `dest_dir` and returns its path.
///
/// A single item is named after that item; two or more become `Archive.zip`.
/// Folders are stored recursively with their own name as the top-level folder,
/// matching what Windows Explorer produces.
pub fn compress_to_zip(items: &[PathBuf], dest_dir: &Path) -> Result<PathBuf, OpError> {
    if items.is_empty() {
        return Err(OpError::Io {
            path: dest_dir.to_path_buf(),
            source: io::Error::new(io::ErrorKind::InvalidInput, "nothing selected"),
        });
    }
    let base = if items.len() == 1 {
        items[0]
            .file_stem()
            .or_else(|| items[0].file_name())
            .map_or_else(|| "Archive".to_owned(), |name| name.to_string_lossy().into_owned())
    } else {
        "Archive".to_owned()
    };
    let target = unique_destination(dest_dir, &format!("{base}.zip"));
    let file = File::create(&target).map_err(OpError::io(&target))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for item in items {
        add_item(&mut zip, item, options)?;
    }

    zip.finish().map_err(|err| OpError::Io {
        path: target.clone(),
        source: io::Error::other(err.to_string()),
    })?;
    Ok(target)
}

fn add_item(
    zip: &mut ZipWriter<File>,
    item: &Path,
    options: SimpleFileOptions,
) -> Result<(), OpError> {
    let Some(parent) = item.parent() else {
        return Err(OpError::Io {
            path: item.to_path_buf(),
            source: io::Error::new(io::ErrorKind::InvalidInput, "item has no parent folder"),
        });
    };
    if item.is_dir() {
        for entry in WalkDir::new(item).follow_links(false) {
            let entry = entry.map_err(|err| OpError::Io {
                path: item.to_path_buf(),
                source: io::Error::other(err.to_string()),
            })?;
            let path = entry.path();
            let Some(relative) = path.strip_prefix(parent).ok() else {
                continue;
            };
            let name = relative.to_string_lossy().replace('\\', "/");
            if entry.file_type().is_symlink() {
                continue;
            }
            if entry.file_type().is_dir() {
                let dir_name = format!("{name}/");
                zip.add_directory(dir_name, options).map_err(|err| OpError::Io {
                    path: path.to_path_buf(),
                    source: io::Error::other(err.to_string()),
                })?;
            } else {
                add_file(zip, path, &name, options)?;
            }
        }
        return Ok(());
    }
    let name = item
        .file_name()
        .map_or_else(|| "file".to_owned(), |name| name.to_string_lossy().into_owned());
    add_file(zip, item, &name, options)
}

fn add_file(
    zip: &mut ZipWriter<File>,
    path: &Path,
    name: &str,
    options: SimpleFileOptions,
) -> Result<(), OpError> {
    zip.start_file(name, options).map_err(|err| OpError::Io {
        path: path.to_path_buf(),
        source: io::Error::other(err.to_string()),
    })?;
    let mut source = File::open(path).map_err(OpError::io(path))?;
    io::copy(&mut source, zip).map_err(OpError::io(path))?;
    Ok(())
}

/// Removes a partially written archive after a failed compression.
pub fn discard_failed_archive(path: &Path) {
    if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip")) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compresses_a_folder_tree() {
        let root = tempfile::tempdir().expect("temp dir");
        let source = root.path().join("project");
        fs::create_dir_all(source.join("src")).expect("mkdir");
        fs::write(source.join("src").join("main.rs"), b"fn main() {}\n").expect("write");
        fs::write(source.join("README.md"), b"# demo\n").expect("write");

        let archive = compress_to_zip(&[source], root.path()).expect("zip");
        assert_eq!(archive.file_name().unwrap(), "project.zip");
        assert!(archive.is_file());
    }

    #[test]
    fn second_archive_gets_a_unique_name() {
        let root = tempfile::tempdir().expect("temp dir");
        let file = root.path().join("notes.txt");
        fs::write(&file, b"hello").expect("write");
        let first = compress_to_zip(std::slice::from_ref(&file), root.path()).expect("first");
        let second = compress_to_zip(&[file], root.path()).expect("second");
        assert_ne!(first, second);
    }
}
