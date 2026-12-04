//! The file-system entry model shown by the explorer.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What kind of item an [`Entry`] represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// A drive letter root such as `C:\` (shown in the "This PC" view).
    Drive,
    /// A folder.
    Directory,
    /// A regular file.
    File,
    /// A symbolic link or shortcut.
    Symlink,
}

/// One item in a folder listing or search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub kind: EntryKind,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub hidden: bool,
}

impl Entry {
    /// Returns `true` for drives and folders, which can be navigated into.
    #[must_use]
    pub fn is_dir(&self) -> bool {
        matches!(self.kind, EntryKind::Drive | EntryKind::Directory)
    }

    /// Lower-cased file extension without the dot, if any. Folders have none.
    #[must_use]
    pub fn extension(&self) -> Option<String> {
        if self.is_dir() {
            return None;
        }
        Path::new(&self.name).extension().map(|ext| ext.to_string_lossy().to_ascii_lowercase())
    }

    /// Human-readable type column text, e.g. "Folder", "PNG image" or "File".
    #[must_use]
    pub fn type_label(&self) -> String {
        match self.kind {
            EntryKind::Drive => "Drive".to_owned(),
            EntryKind::Directory => "Folder".to_owned(),
            EntryKind::Symlink => "Shortcut".to_owned(),
            EntryKind::File => match self.extension() {
                Some(ext) => format!("{} file", ext.to_ascii_uppercase()),
                None => "File".to_owned(),
            },
        }
    }
}
