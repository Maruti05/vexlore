//! Validation of file and folder names against Windows rules.

use thiserror::Error;

/// Reasons a proposed name is rejected.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NameError {
    #[error("The name cannot be empty.")]
    Empty,
    #[error("The name cannot contain any of these characters: < > : \" / \\ | ? *")]
    InvalidCharacter,
    #[error("The name cannot end with a space or a period.")]
    TrailingDotOrSpace,
    #[error("\"{0}\" is reserved by Windows. Choose a different name.")]
    Reserved(String),
    #[error("The name is longer than 255 characters.")]
    TooLong,
}

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Checks that `name` is a single valid Windows file or folder name.
pub fn validate_name(name: &str) -> Result<(), NameError> {
    if name.trim().is_empty() {
        return Err(NameError::Empty);
    }
    if name.chars().any(|c| "<>:\"/\\|?*".contains(c) || c.is_control()) {
        return Err(NameError::InvalidCharacter);
    }
    if name.ends_with(' ') || name.ends_with('.') {
        return Err(NameError::TrailingDotOrSpace);
    }
    if name.chars().count() > 255 {
        return Err(NameError::TooLong);
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        return Err(NameError::Reserved(name.to_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_names() {
        assert!(validate_name("Project notes.md").is_ok());
        assert!(validate_name("archive.tar.gz").is_ok());
    }

    #[test]
    fn rejects_invalid_names() {
        assert_eq!(validate_name("  "), Err(NameError::Empty));
        assert_eq!(validate_name("a:b"), Err(NameError::InvalidCharacter));
        assert_eq!(validate_name("name."), Err(NameError::TrailingDotOrSpace));
        assert!(matches!(validate_name("con.txt"), Err(NameError::Reserved(_))));
        assert_eq!(validate_name(&"x".repeat(256)), Err(NameError::TooLong));
    }
}
