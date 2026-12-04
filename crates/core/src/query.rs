//! The search query language.
//!
//! Supported syntax (more operators are planned, see the PRD):
//!
//! | Syntax            | Meaning                                        |
//! |-------------------|------------------------------------------------|
//! | `report`          | name contains `report` (case-insensitive)      |
//! | `"exact phrase"`  | name contains the quoted text                   |
//! | `-draft`          | name must NOT contain `draft`                   |
//! | `ext:rs,toml`     | extension is one of the listed values           |
//! | `size:>10mb`      | size greater than (also `<`, or exact value)    |
//! | `type:folder`     | only folders (`file` for files only)            |

use crate::entry::Entry;

/// Restricts results to files or folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindFilter {
    File,
    Folder,
}

/// A parsed search query. Empty queries match everything.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Query {
    /// Lower-cased substrings that must all appear in the name.
    pub includes: Vec<String>,
    /// Lower-cased substrings that must not appear in the name.
    pub excludes: Vec<String>,
    /// Lower-cased extensions, any of which is accepted.
    pub extensions: Vec<String>,
    pub kind: Option<KindFilter>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
}

impl Query {
    /// Parses user input. Unknown or malformed operators are treated as plain text,
    /// so typing never produces an error while the user is still typing.
    #[must_use]
    pub fn parse(input: &str) -> Self {
        let mut query = Self::default();
        for token in tokenize(input) {
            query.apply_token(&token.text, token.quoted);
        }
        query
    }

    /// `true` when the query has no constraints at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.includes.is_empty()
            && self.excludes.is_empty()
            && self.extensions.is_empty()
            && self.kind.is_none()
            && self.min_size.is_none()
            && self.max_size.is_none()
    }

    /// Returns `true` when `entry` satisfies every constraint.
    #[must_use]
    pub fn matches(&self, entry: &Entry) -> bool {
        let name = entry.name.to_lowercase();

        if !self.includes.iter().all(|term| name.contains(term.as_str())) {
            return false;
        }
        if self.excludes.iter().any(|term| name.contains(term.as_str())) {
            return false;
        }
        match self.kind {
            Some(KindFilter::Folder) if !entry.is_dir() => return false,
            Some(KindFilter::File) if entry.is_dir() => return false,
            _ => {}
        }
        if !self.extensions.is_empty() {
            let Some(ext) = entry.extension() else {
                return false;
            };
            if !self.extensions.contains(&ext) {
                return false;
            }
        }
        if self.min_size.is_some() || self.max_size.is_some() {
            if entry.is_dir() {
                return false;
            }
            if self.min_size.is_some_and(|min| entry.size < min) {
                return false;
            }
            if self.max_size.is_some_and(|max| entry.size > max) {
                return false;
            }
        }
        true
    }

    fn apply_token(&mut self, text: &str, quoted: bool) {
        if quoted {
            if !text.is_empty() {
                self.includes.push(text.to_lowercase());
            }
            return;
        }
        if let Some(term) = text.strip_prefix('-').filter(|t| !t.is_empty()) {
            self.excludes.push(term.to_lowercase());
            return;
        }
        if let Some((key, value)) = text.split_once(':') {
            if self.apply_operator(&key.to_lowercase(), value) {
                return;
            }
        }
        if !text.is_empty() {
            self.includes.push(text.to_lowercase());
        }
    }

    /// Returns `true` if the operator was recognised and applied.
    fn apply_operator(&mut self, key: &str, value: &str) -> bool {
        match key {
            "ext" => {
                let exts: Vec<String> = value
                    .split(',')
                    .map(|e| e.trim().trim_start_matches('.').to_lowercase())
                    .filter(|e| !e.is_empty())
                    .collect();
                if exts.is_empty() {
                    return false;
                }
                self.extensions.extend(exts);
                true
            }
            "type" => match value.to_lowercase().as_str() {
                "folder" | "folders" | "dir" => {
                    self.kind = Some(KindFilter::Folder);
                    true
                }
                "file" | "files" => {
                    self.kind = Some(KindFilter::File);
                    true
                }
                _ => false,
            },
            "size" => {
                let (op, number) = match value.chars().next() {
                    Some('>') => ('>', &value[1..]),
                    Some('<') => ('<', &value[1..]),
                    _ => ('=', value),
                };
                let Some(bytes) = parse_size(number) else {
                    return false;
                };
                match op {
                    '>' => self.min_size = Some(bytes),
                    '<' => self.max_size = Some(bytes),
                    _ => {
                        self.min_size = Some(bytes);
                        self.max_size = Some(bytes);
                    }
                }
                true
            }
            _ => false,
        }
    }
}

#[derive(Debug)]
struct Token {
    text: String,
    quoted: bool,
}

/// Splits on whitespace while keeping `"quoted phrases"` together.
fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for c in input.chars() {
        match c {
            '"' => {
                if in_quotes {
                    tokens.push(Token { text: std::mem::take(&mut current), quoted: true });
                }
                in_quotes = !in_quotes;
            }
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    tokens.push(Token { text: std::mem::take(&mut current), quoted: false });
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(Token { text: current, quoted: in_quotes });
    }
    tokens
}

/// Parses sizes such as `500`, `10kb`, `1.5 MB` or `2gb` (binary units).
#[must_use]
pub fn parse_size(input: &str) -> Option<u64> {
    let input = input.trim().to_lowercase();
    let split = input.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(input.len());
    let (number, unit) = input.split_at(split);
    let number: f64 = number.parse().ok()?;
    let multiplier: f64 = match unit.trim() {
        "" | "b" => 1.0,
        "k" | "kb" => 1024.0,
        "m" | "mb" => 1024.0 * 1024.0,
        "g" | "gb" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    if !number.is_finite() || number < 0.0 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some((number * multiplier) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::EntryKind;
    use std::path::PathBuf;

    fn entry(name: &str, kind: EntryKind, size: u64) -> Entry {
        Entry {
            name: name.to_owned(),
            path: PathBuf::from(name),
            kind,
            size,
            modified: None,
            hidden: false,
        }
    }

    #[test]
    fn plain_terms_are_case_insensitive() {
        let q = Query::parse("Report");
        assert!(q.matches(&entry("annual-REPORT.pdf", EntryKind::File, 1)));
        assert!(!q.matches(&entry("notes.txt", EntryKind::File, 1)));
    }

    #[test]
    fn quoted_phrases_and_excludes() {
        let q = Query::parse("\"final draft\" -old");
        assert!(q.matches(&entry("final draft.docx", EntryKind::File, 1)));
        assert!(!q.matches(&entry("final draft old.docx", EntryKind::File, 1)));
        assert!(!q.matches(&entry("final.docx", EntryKind::File, 1)));
    }

    #[test]
    fn extension_and_size_operators() {
        let q = Query::parse("ext:rs,toml size:>1kb");
        assert!(q.matches(&entry("main.rs", EntryKind::File, 4096)));
        assert!(!q.matches(&entry("main.rs", EntryKind::File, 10)));
        assert!(!q.matches(&entry("main.md", EntryKind::File, 4096)));
    }

    #[test]
    fn type_operator_filters_kind() {
        let q = Query::parse("type:folder src");
        assert!(q.matches(&entry("src", EntryKind::Directory, 0)));
        assert!(!q.matches(&entry("src.zip", EntryKind::File, 1)));
    }

    #[test]
    fn malformed_operators_fall_back_to_text() {
        let q = Query::parse("size:huge ext: a:b");
        assert_eq!(q.includes, ["size:huge", "ext:", "a:b"]);
        assert_eq!(q.extensions, Vec::<String>::new());
    }

    #[test]
    fn parses_size_units() {
        assert_eq!(parse_size("2kb"), Some(2048));
        assert_eq!(parse_size("1.5 MB"), Some(1_572_864));
        assert_eq!(parse_size("12xb"), None);
        assert_eq!(parse_size("-3"), None);
    }

    #[test]
    fn empty_query_matches_everything() {
        assert!(Query::parse("   ").is_empty());
        assert!(Query::parse("").matches(&entry("anything", EntryKind::File, 0)));
    }
}
