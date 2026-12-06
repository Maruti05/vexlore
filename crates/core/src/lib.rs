//! Pure domain logic for Vexlore.
//!
//! This crate has no dependency on the UI framework or on Windows APIs, so
//! everything in it is unit-testable and portable.

pub mod entry;
pub mod error;
pub mod filetype;
pub mod format;
pub mod group;
pub mod name;
pub mod query;
pub mod sort;
pub mod tags;

pub use entry::{Entry, EntryKind};
pub use error::{Severity, UserError};
pub use group::GroupBy;
pub use query::Query;
pub use sort::{SortKey, SortSpec};
pub use tags::{ColorLabel, TagIndex, TagInfo};
