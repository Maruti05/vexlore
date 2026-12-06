//! Filesystem adapter: listings, drives, quick access, file operations and
//! Windows shell integration.
//!
//! Nothing in this crate touches the UI. Functions are blocking and are meant
//! to be called from background threads or executors.

pub mod archive;
pub mod hash;
pub mod listing;
pub mod ops;
pub mod places;
pub mod shell;
pub mod space;

pub use archive::compress_to_zip;
pub use hash::{Algorithm, Checksums, checksums, hash_file};
pub use listing::{build_entry, list_dir, list_drives};
pub use ops::{OpError, TrashedItem, restore_trashed, trash_paths};
pub use places::{QuickLink, quick_access};
pub use space::{DriveSpace, drive_spaces};
