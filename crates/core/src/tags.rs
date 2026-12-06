//! File tags and colour labels.
//!
//! Tags live beside the filesystem instead of inside it: a small index keyed by
//! absolute path. That keeps the feature portable, works on network shares and
//! needs no alternate data streams or unsafe code. The index is pure data so the
//! search worker can share it across threads.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The fixed colour-label palette shown in the tag editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorLabel {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Gray,
}

impl ColorLabel {
    pub const ALL: [Self; 7] =
        [Self::Red, Self::Orange, Self::Yellow, Self::Green, Self::Blue, Self::Purple, Self::Gray];

    /// Stable identifier used in settings and queries.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Gray => "gray",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Red => "Red",
            Self::Orange => "Orange",
            Self::Yellow => "Yellow",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Purple => "Purple",
            Self::Gray => "Gray",
        }
    }

    /// `0xRRGGBB` used by the UI for dots and swatches. These are the standard
    /// saturated macOS system colours so labels read clearly on both themes.
    #[must_use]
    pub const fn rgb(self) -> u32 {
        match self {
            Self::Red => 0xff_3b_30,
            Self::Orange => 0xff_95_00,
            Self::Yellow => 0xff_cc_00,
            Self::Green => 0x34_c7_59,
            Self::Blue => 0x00_7a_ff,
            Self::Purple => 0xaf_52_de,
            Self::Gray => 0x8e_8e_93,
        }
    }

    #[must_use]
    pub fn from_key(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "red" => Some(Self::Red),
            "orange" => Some(Self::Orange),
            "yellow" => Some(Self::Yellow),
            "green" => Some(Self::Green),
            "blue" => Some(Self::Blue),
            "purple" => Some(Self::Purple),
            "gray" | "grey" => Some(Self::Gray),
            _ => None,
        }
    }
}

/// Tags and label attached to one file or folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagInfo {
    /// Display-cased tag names, unique and in insertion order.
    pub tags: Vec<String>,
    pub color: Option<ColorLabel>,
}

impl TagInfo {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.color.is_none()
    }

    /// `true` when any tag matches `tag`, ignoring case.
    #[must_use]
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|existing| existing.eq_ignore_ascii_case(tag))
    }

    /// Adds tags while trimming, dropping blanks and keeping names unique.
    pub fn extend_tags<I, S>(&mut self, tags: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for tag in tags {
            let tag = tag.as_ref().trim();
            if !tag.is_empty() && !self.has_tag(tag) {
                self.tags.push(tag.to_owned());
            }
        }
    }
}

/// Path -> tag information. Cloned cheaply behind an `Arc` for searches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagIndex {
    entries: BTreeMap<PathBuf, TagInfo>,
}

impl TagIndex {
    #[must_use]
    pub fn get(&self, path: &Path) -> Option<&TagInfo> {
        self.entries.get(path)
    }

    /// Removes the entry when `info` is empty so the index stays compact.
    pub fn set(&mut self, path: impl Into<PathBuf>, info: TagInfo) {
        let path = path.into();
        if info.is_empty() {
            self.entries.remove(&path);
        } else {
            self.entries.insert(path, info);
        }
    }

    pub fn remove(&mut self, path: &Path) -> Option<TagInfo> {
        self.entries.remove(path)
    }

    /// Updates every tag record under `from` to live under `to`.
    pub fn move_subtree(&mut self, from: &Path, to: &Path) {
        let moved: Vec<(PathBuf, TagInfo)> = self
            .entries
            .iter()
            .filter(|(path, _)| path.starts_with(from))
            .map(|(path, info)| (path.clone(), info.clone()))
            .collect();
        for (path, info) in moved {
            self.entries.remove(&path);
            if let Ok(rest) = path.strip_prefix(from) {
                let destination =
                    if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) };
                self.entries.insert(destination, info);
            }
        }
    }

    /// Duplicates tag records under a newly copied tree.
    pub fn copy_subtree(&mut self, from: &Path, to: &Path) {
        let copied: Vec<(PathBuf, TagInfo)> = self
            .entries
            .iter()
            .filter(|(path, _)| path.starts_with(from))
            .map(|(path, info)| (path.clone(), info.clone()))
            .collect();
        for (path, info) in copied {
            if let Ok(rest) = path.strip_prefix(from) {
                let destination =
                    if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) };
                self.entries.insert(destination, info);
            }
        }
    }

    /// Drops tag records under a deleted path.
    pub fn remove_subtree(&mut self, path: &Path) {
        self.entries.retain(|entry, _| !entry.starts_with(path));
    }

    pub fn iter(&self) -> impl Iterator<Item = (&PathBuf, &TagInfo)> {
        self.entries.iter()
    }

    /// Number of items carrying a particular colour label.
    #[must_use]
    pub fn count_color(&self, color: ColorLabel) -> usize {
        self.entries.values().filter(|info| info.color == Some(color)).count()
    }

    /// Colours currently in use, in palette order.
    #[must_use]
    pub fn used_colors(&self) -> Vec<(ColorLabel, usize)> {
        ColorLabel::ALL
            .into_iter()
            .filter_map(|color| {
                let count = self.count_color(color);
                (count > 0).then_some((color, count))
            })
            .collect()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_info_is_not_stored() {
        let mut index = TagIndex::default();
        index.set(PathBuf::from("a.txt"), TagInfo::default());
        assert!(index.is_empty());
    }

    #[test]
    fn tags_are_trimmed_unique_and_case_insensitive() {
        let mut info = TagInfo::default();
        info.extend_tags([" work ", "Work", "", "personal"]);
        assert_eq!(info.tags, ["work", "personal"]);
    }

    #[test]
    fn subtrees_move_copy_and_remove() {
        let mut index = TagIndex::default();
        index.set(PathBuf::from("a/one.txt"), TagInfo { tags: vec!["x".into()], color: None });
        index.move_subtree(Path::new("a"), Path::new("b"));
        assert!(index.get(Path::new("b/one.txt")).is_some());
        index.copy_subtree(Path::new("b"), Path::new("c"));
        assert!(index.get(Path::new("c/one.txt")).is_some());
        index.remove_subtree(Path::new("b"));
        assert!(index.get(Path::new("b/one.txt")).is_none());
        assert!(index.get(Path::new("c/one.txt")).is_some());
    }

    #[test]
    fn moving_a_single_file_keeps_the_exact_path() {
        let mut index = TagIndex::default();
        index.set(PathBuf::from(r"C:\work\a.txt"), TagInfo { tags: vec!["x".into()], color: None });
        index.move_subtree(Path::new(r"C:\work\a.txt"), Path::new(r"C:\work\b.txt"));
        assert!(index.get(Path::new(r"C:\work\b.txt")).is_some());
        assert!(index.get(Path::new(r"C:\work\a.txt")).is_none());
    }

    #[test]
    fn counts_labels_in_use() {
        let mut index = TagIndex::default();
        index.set(PathBuf::from("a"), TagInfo { tags: Vec::new(), color: Some(ColorLabel::Red) });
        index.set(PathBuf::from("b"), TagInfo { tags: Vec::new(), color: Some(ColorLabel::Red) });
        index.set(PathBuf::from("c"), TagInfo { tags: Vec::new(), color: Some(ColorLabel::Blue) });
        index.set(PathBuf::from("d"), TagInfo { tags: vec!["work".into()], color: None });
        assert_eq!(index.count_color(ColorLabel::Red), 2);
        assert_eq!(index.count_color(ColorLabel::Green), 0);
        assert_eq!(index.used_colors(), vec![(ColorLabel::Red, 2), (ColorLabel::Blue, 1)]);
    }
}
