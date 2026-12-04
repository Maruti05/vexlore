//! Turns low-level errors into messages a person can act on.
//!
//! Raw Windows error codes and `io::ErrorKind` values never reach the UI.
//! Every failure is mapped to a [`UserError`] with a short title, a plain
//! explanation, and a severity. The technical details are written to the log.

use std::io::{self, ErrorKind};

/// How serious a message is, used to pick its colour and icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// A message suitable for showing to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserError {
    pub title: String,
    pub detail: String,
    pub severity: Severity,
}

impl UserError {
    #[must_use]
    pub fn new(title: impl Into<String>, detail: impl Into<String>, severity: Severity) -> Self {
        Self { title: title.into(), detail: detail.into(), severity }
    }

    /// Generic fallback used when nothing more specific is known.
    #[must_use]
    pub fn unexpected(context: &str) -> Self {
        Self::new(
            format!("{context} failed"),
            "An unexpected problem occurred. Technical details were saved to the log folder.",
            Severity::Error,
        )
    }
}

/// Maps an I/O error from `context` (e.g. "Opening folder") to a [`UserError`].
///
/// Windows error codes are checked first because they are more precise than
/// the generic `ErrorKind` values.
#[must_use]
pub fn describe_io_error(err: &io::Error, context: &str) -> UserError {
    let (title, detail, severity) = match err.raw_os_error() {
        Some(21) => (
            "Drive not ready",
            "The drive is not ready. It may have been disconnected or ejected.",
            Severity::Warning,
        ),
        Some(32 | 33) => (
            "File in use",
            "Another program is using this item. Close that program and try again.",
            Severity::Warning,
        ),
        Some(112 | 39) => (
            "Not enough space",
            "The destination drive does not have enough free space.",
            Severity::Error,
        ),
        Some(206) => (
            "Path too long",
            "This path is longer than Windows allows. Move the item closer to the drive root.",
            Severity::Warning,
        ),
        Some(1920) => (
            "Access blocked",
            "Windows blocked access to this location. Check the security settings of the folder.",
            Severity::Warning,
        ),
        _ => match err.kind() {
            ErrorKind::NotFound => (
                "Item not found",
                "It may have been moved, renamed or deleted. Refresh the view and try again.",
                Severity::Warning,
            ),
            ErrorKind::PermissionDenied => (
                "Access denied",
                "You do not have permission to use this location. Choose another folder or check its permissions.",
                Severity::Warning,
            ),
            ErrorKind::AlreadyExists => (
                "Already exists",
                "An item with this name already exists in the destination.",
                Severity::Warning,
            ),
            ErrorKind::NotADirectory => {
                ("Not a folder", "This location is not a folder.", Severity::Warning)
            }
            ErrorKind::IsADirectory => (
                "Is a folder",
                "This operation needs a file, but a folder was selected.",
                Severity::Warning,
            ),
            ErrorKind::TimedOut => (
                "Location not responding",
                "The location did not respond in time. It may be a slow or offline network share.",
                Severity::Warning,
            ),
            _ => return UserError::unexpected(context),
        },
    };
    UserError::new(format!("{context}: {title}"), detail, severity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_kinds() {
        let err = io::Error::from(ErrorKind::PermissionDenied);
        let user = describe_io_error(&err, "Opening folder");
        assert_eq!(user.title, "Opening folder: Access denied");
        assert_eq!(user.severity, Severity::Warning);
    }

    #[test]
    fn maps_windows_codes_before_kinds() {
        let err = io::Error::from_raw_os_error(21);
        let user = describe_io_error(&err, "Reading drive");
        assert!(user.title.ends_with("Drive not ready"));
    }

    #[test]
    fn unknown_errors_fall_back_to_generic_message() {
        let err = io::Error::other("boom");
        let user = describe_io_error(&err, "Copying");
        assert_eq!(user.title, "Copying failed");
        assert_eq!(user.severity, Severity::Error);
    }
}
