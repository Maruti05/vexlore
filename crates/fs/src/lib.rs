//! Filesystem adapter: listings, drives, quick access, file operations and
//! Windows shell integration.
//!
//! Nothing in this crate touches the UI. Functions are blocking and are meant
//! to be called from background threads or executors.

pub mod listing;
pub mod ops;
pub mod places;
pub mod shell;

pub use listing::{build_entry, list_dir, list_drives};
pub use ops::OpError;
pub use places::{QuickLink, quick_access};
