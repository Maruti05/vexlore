//! The search query language.
//!
//! Supported syntax:
//!
//! | Syntax                | Meaning                                        |
//! |-----------------------|------------------------------------------------|
//! | `report`              | name contains `report` (case-insensitive)      |
//! | `"exact phrase"`      | name contains the quoted text                  |
//! | `-draft`              | name must NOT contain `draft`                  |
//! | `ext:rs,toml`         | extension is one of the listed values          |
//! | `type:image`          | common categories: image, video, audio,        |
//! |                       | document, archive, code, file, folder          |
//! | `size:>10mb`          | size comparison (also `>10mb` shorthand)       |
//! | `modified:thisweek`   | modified in the last 7 days (`today`, `month`, |
//! |                       | `year`, `7d`)                                  |
//! | `tag:work`            | has every listed tag                           |
//! | `untagged`            | has no tags at all                             |
//! | `color:red`           | has one of the listed colour labels            |
//!
//! Unknown or malformed operators are treated as plain text, so typing never
//! produces an error while the user is still typing.

use std::time::{Duration, SystemTime};

use crate::entry::Entry;
use crate::tags::{ColorLabel, TagIndex};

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
    /// Lower-cased tags, all of which must be present.
    pub tags: Vec<String>,
    /// `Some(false)` for untagged, `Some(true)` for any tag.
    pub tagged: Option<bool>,
    /// Colour labels, any of which is accepted.
    pub colors: Vec<ColorLabel>,
    /// Require that no colour label is set.
    pub colorless: bool,
    /// Lower bound on the modification time.
    pub modified_after: Option<SystemTime>,
    /// Upper bound on the modification time.
    pub modified_before: Option<SystemTime>,
}

impl Query {
    /// Parses user input. Unknown or malformed operators are treated as plain text.
    #[must_use]
    pub fn parse(input: &str) -> Self {
        let mut query = Self::default();
        for token in normalize_tokens(&tokenize(input)) {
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
            && self.tags.is_empty()
            && self.tagged.is_none()
            && self.colors.is_empty()
            && !self.colorless
            && self.modified_after.is_none()
            && self.modified_before.is_none()
    }

    /// Returns `true` when `entry` satisfies every constraint, ignoring tags.
    #[must_use]
    pub fn matches(&self, entry: &Entry) -> bool {
        self.matches_in(entry, &TagIndex::default())
    }

    /// Returns `true` when `entry` satisfies every constraint, including tags
    /// and colour labels from `tags`.
    #[must_use]
    pub fn matches_in(&self, entry: &Entry, tags: &TagIndex) -> bool {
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

        if self.modified_after.is_some() || self.modified_before.is_some() {
            let Some(modified) = entry.modified else {
                return false;
            };
            if self.modified_after.is_some_and(|after| modified < after) {
                return false;
            }
            if self.modified_before.is_some_and(|before| modified > before) {
                return false;
            }
        }

        let info = tags.get(&entry.path);
        match self.tagged {
            Some(false) if info.is_some_and(|info| !info.tags.is_empty()) => return false,
            Some(true) if info.is_none_or(|info| info.tags.is_empty()) => return false,
            _ => {}
        }
        if !self.tags.is_empty() {
            let Some(info) = info else {
                return false;
            };
            if !self.tags.iter().all(|tag| info.has_tag(tag)) {
                return false;
            }
        }
        if self.colorless && info.and_then(|info| info.color).is_some() {
            return false;
        }
        if !self.colors.is_empty() {
            let Some(color) = info.and_then(|info| info.color) else {
                return false;
            };
            if !self.colors.contains(&color) {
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
        if text.eq_ignore_ascii_case("untagged") {
            self.tagged = Some(false);
            return;
        }
        if text.eq_ignore_ascii_case("tagged") {
            self.tagged = Some(true);
            return;
        }
        if let Some(term) = text.strip_prefix('-').filter(|t| !t.is_empty()) {
            self.excludes.push(term.to_lowercase());
            return;
        }
        // Shorthand size comparison: `>100mb` or `>100 MB` (normalised).
        if let Some(rest) = text.strip_prefix('>')
            && let Some(bytes) = parse_size(rest)
        {
            self.min_size = Some(bytes);
            return;
        }
        if let Some(rest) = text.strip_prefix('<')
            && let Some(bytes) = parse_size(rest)
        {
            self.max_size = Some(bytes);
            return;
        }
        if let Some((key, value)) = text.split_once(':')
            && self.apply_operator(&key.to_lowercase(), value)
        {
            return;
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
            "type" => {
                let value = value.to_lowercase();
                match value.as_str() {
                    "folder" | "folders" | "dir" | "directories" => {
                        self.kind = Some(KindFilter::Folder);
                        true
                    }
                    "file" | "files" => {
                        self.kind = Some(KindFilter::File);
                        true
                    }
                    _ => {
                        let Some(exts) = extensions_for_type(&value) else {
                            return false;
                        };
                        self.kind = Some(KindFilter::File);
                        self.extensions.extend(exts.iter().map(|ext| (*ext).to_owned()));
                        true
                    }
                }
            }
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
            "modified" | "date" => apply_modified(self, value),
            "tag" => {
                let value = value.trim();
                if value.is_empty() {
                    return false;
                }
                match value.to_ascii_lowercase().as_str() {
                    "none" | "untagged" => self.tagged = Some(false),
                    "any" | "tagged" => self.tagged = Some(true),
                    _ => {
                        for tag in value.split(',') {
                            let tag = tag.trim().to_lowercase();
                            if !tag.is_empty() && !self.tags.contains(&tag) {
                                self.tags.push(tag);
                            }
                        }
                    }
                }
                true
            }
            "color" | "colour" | "label" => {
                let value = value.trim().to_lowercase();
                if value == "none" {
                    self.colorless = true;
                    return true;
                }
                let mut parsed = Vec::new();
                for name in value.split(',') {
                    let Some(color) = ColorLabel::from_key(name.trim()) else {
                        return false;
                    };
                    if !parsed.contains(&color) {
                        parsed.push(color);
                    }
                }
                if parsed.is_empty() {
                    return false;
                }
                self.colors.extend(parsed);
                true
            }
            _ => false,
        }
    }
}

fn apply_modified(query: &mut Query, value: &str) -> bool {
    let now = SystemTime::now();
    let value = value.trim().to_ascii_lowercase();
    let days = match value.as_str() {
        "today" | "1d" => Some(1),
        "week" | "thisweek" | "7d" => Some(7),
        "month" | "thismonth" | "30d" => Some(30),
        "year" | "thisyear" | "365d" => Some(365),
        other => other.strip_suffix('d').and_then(|n| n.parse::<u64>().ok()),
    };
    let Some(days) = days else {
        return false;
    };
    let after = now.checked_sub(Duration::from_secs(days.saturating_mul(86_400)));
    query.modified_after = after;
    query.modified_before = None;
    true
}

fn extensions_for_type(value: &str) -> Option<&'static [&'static str]> {
    match value {
        "image" | "images" | "photo" | "photos" => Some(&[
            "jpg", "jpeg", "png", "gif", "bmp", "webp", "svg", "tif", "tiff", "ico", "heic", "avif",
        ]),
        "video" | "videos" | "movie" | "movies" => {
            Some(&["mp4", "mkv", "avi", "mov", "wmv", "webm", "m4v"])
        }
        "audio" | "music" => Some(&["mp3", "wav", "flac", "ogg", "m4a", "aac", "wma"]),
        "document" | "documents" | "doc" => Some(&[
            "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "md", "rtf", "odt", "csv",
        ]),
        "archive" | "archives" => Some(&["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso"]),
        "code" | "source" => Some(&[
            "rs", "py", "js", "ts", "tsx", "jsx", "java", "c", "cpp", "h", "hpp", "cs", "go", "rb",
            "php", "html", "css", "json", "toml", "yaml", "yml", "sh", "ps1", "sql",
        ]),
        _ => None,
    }
}

#[derive(Debug, Clone)]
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

/// Joins `> 100 mb` and `>100 mb` into `>100mb` before parsing.
fn normalize_tokens(tokens: &[Token]) -> Vec<Token> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut index = 0;
    while index < tokens.len() {
        let token = &tokens[index];
        if !token.quoted {
            if (token.text == ">" || token.text == "<")
                && index + 1 < tokens.len()
                && !tokens[index + 1].quoted
                && is_number(&tokens[index + 1].text)
            {
                let mut text = format!("{}{}", token.text, tokens[index + 1].text);
                let mut consumed = 2;
                if index + 2 < tokens.len()
                    && !tokens[index + 2].quoted
                    && is_unit(&tokens[index + 2].text)
                {
                    text.push_str(&tokens[index + 2].text);
                    consumed = 3;
                }
                out.push(Token { text, quoted: false });
                index += consumed;
                continue;
            }
            if (token.text.starts_with('>') || token.text.starts_with('<'))
                && is_number(&token.text[1..])
                && index + 1 < tokens.len()
                && !tokens[index + 1].quoted
                && is_unit(&tokens[index + 1].text)
            {
                out.push(Token {
                    text: format!("{}{}", token.text, tokens[index + 1].text),
                    quoted: false,
                });
                index += 2;
                continue;
            }
        }
        out.push(token.clone());
        index += 1;
    }
    out
}

fn is_number(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|c| c.is_ascii_digit() || c == '.')
}

fn is_unit(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "b" | "k" | "kb" | "m" | "mb" | "g" | "gb" | "t" | "tb"
    )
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
    use crate::tags::TagInfo;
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

    fn tagged(name: &str, tags: &[&str], color: Option<ColorLabel>) -> (Entry, TagIndex) {
        let mut index = TagIndex::default();
        let mut info = TagInfo { color, ..TagInfo::default() };
        info.extend_tags(tags);
        index.set(PathBuf::from(name), info);
        (entry(name, EntryKind::File, 1), index)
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
    fn size_shorthand_accepts_spaces() {
        let q = Query::parse("> 100 kb");
        assert_eq!(q.min_size, Some(102_400));
        assert!(q.matches(&entry("big.bin", EntryKind::File, 200_000)));
        assert!(!q.matches(&entry("small.bin", EntryKind::File, 100)));
    }

    #[test]
    fn type_operator_filters_kind_and_categories() {
        let q = Query::parse("type:folder src");
        assert!(q.matches(&entry("src", EntryKind::Directory, 0)));
        assert!(!q.matches(&entry("src.zip", EntryKind::File, 1)));

        let images = Query::parse("type:image");
        assert!(images.matches(&entry("photo.PNG", EntryKind::File, 1)));
        assert!(!images.matches(&entry("notes.txt", EntryKind::File, 1)));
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

    #[test]
    fn tag_and_colour_filters_use_the_index() {
        let (work, index) = tagged("report.txt", &["work", "urgent"], Some(ColorLabel::Red));
        assert!(Query::parse("tag:work").matches_in(&work, &index));
        assert!(Query::parse("tag:work,urgent").matches_in(&work, &index));
        assert!(!Query::parse("tag:personal").matches_in(&work, &index));
        assert!(Query::parse("tagged").matches_in(&work, &index));
        assert!(!Query::parse("untagged").matches_in(&work, &index));
        assert!(Query::parse("color:red").matches_in(&work, &index));
        assert!(!Query::parse("color:blue").matches_in(&work, &index));
        assert!(!Query::parse("color:none").matches_in(&work, &index));
    }

    #[test]
    fn untagged_matches_files_without_records() {
        let index = TagIndex::default();
        let file = entry("plain.txt", EntryKind::File, 1);
        assert!(Query::parse("untagged").matches_in(&file, &index));
        assert!(!Query::parse("tagged").matches_in(&file, &index));
        assert!(Query::parse("tag:none").matches_in(&file, &index));
    }

    #[test]
    fn modified_ranges_filter_old_files() {
        let mut recent = entry("new.txt", EntryKind::File, 1);
        recent.modified = Some(SystemTime::now());
        let mut old = entry("old.txt", EntryKind::File, 1);
        old.modified = Some(SystemTime::now() - Duration::from_hours(30 * 24));
        let q = Query::parse("modified:thisweek");
        assert!(q.matches(&recent));
        assert!(!q.matches(&old));
    }
}
