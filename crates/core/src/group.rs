//! Grouping: arranges a listing into labelled sections (by type, date or size).
//!
//! Groups are contiguous runs in the arranged list, so the UI can draw a
//! header line before each run and keep keyboard selection indices valid.

use std::cmp::Ordering;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::entry::Entry;
use crate::sort::{SortSpec, sort_entries};

/// What the listing is grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupBy {
    #[default]
    None,
    Type,
    Modified,
    Size,
}

impl GroupBy {
    /// The group an entry belongs to: `(rank, label)`. Lower ranks come first.
    #[must_use]
    pub fn key(self, entry: &Entry, now: SystemTime) -> (u8, String) {
        match self {
            Self::None => (0, String::new()),
            Self::Type => (0, entry.type_label()),
            Self::Modified => modified_key(entry.modified, now),
            Self::Size => size_key(entry),
        }
    }

    /// Human-readable name used in the group menu.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Type => "Type",
            Self::Modified => "Date modified",
            Self::Size => "Size",
        }
    }
}

fn modified_key(modified: Option<SystemTime>, now: SystemTime) -> (u8, String) {
    const DAY: u64 = 86_400;
    let Some(modified) = modified else {
        return (5, "Unknown date".to_owned());
    };
    // Future timestamps (clock skew, network shares) count as "today".
    let age = now.duration_since(modified).unwrap_or(Duration::ZERO).as_secs();
    let (rank, label) = match age {
        a if a < DAY => (0, "Today"),
        a if a < 2 * DAY => (1, "Yesterday"),
        a if a < 7 * DAY => (2, "Earlier this week"),
        a if a < 30 * DAY => (3, "Earlier this month"),
        _ => (4, "Older"),
    };
    (rank, label.to_owned())
}

fn size_key(entry: &Entry) -> (u8, String) {
    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * MB;
    if entry.is_dir() {
        return (0, "Folders".to_owned());
    }
    let (rank, label) = match entry.size {
        s if s < MB => (1, "Under 1 MB"),
        s if s < 100 * MB => (2, "1 MB to 100 MB"),
        s if s < GB => (3, "100 MB to 1 GB"),
        _ => (4, "Over 1 GB"),
    };
    (rank, label.to_owned())
}

/// Sorts `entries` by `spec`, then makes each group contiguous, keeping the
/// sort order inside each group.
pub fn arrange(entries: &mut Vec<Entry>, spec: SortSpec, group: GroupBy, now: SystemTime) {
    sort_entries(entries, spec);
    if group == GroupBy::None {
        return;
    }
    let keys: Vec<(u8, String)> = entries.iter().map(|e| group.key(e, now)).collect();
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|&a, &b| match keys[a].cmp(&keys[b]) {
        Ordering::Equal => a.cmp(&b),
        other => other,
    });
    let arranged: Vec<Entry> = order.into_iter().map(|i| entries[i].clone()).collect();
    *entries = arranged;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::EntryKind;
    use std::path::PathBuf;

    fn file(name: &str, size: u64) -> Entry {
        Entry {
            name: name.to_owned(),
            path: PathBuf::from(name),
            kind: EntryKind::File,
            size,
            modified: None,
            hidden: false,
        }
    }

    #[test]
    fn size_groups_are_ordered_and_contiguous() {
        let mut items = vec![
            file("big", 2 * 1024 * 1024 * 1024),
            file("tiny", 10),
            file("mid", 5 * 1024 * 1024),
            file("tiny2", 20),
        ];
        arrange(&mut items, SortSpec::default(), GroupBy::Size, SystemTime::now());
        let names: Vec<_> = items.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["tiny", "tiny2", "mid", "big"]);
    }

    #[test]
    fn type_groups_keep_sort_order_inside_each_group() {
        let mut items = vec![file("b.rs", 1), file("a.py", 1), file("a.rs", 1)];
        arrange(&mut items, SortSpec::default(), GroupBy::Type, SystemTime::now());
        let names: Vec<_> = items.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a.py", "a.rs", "b.rs"]);
    }

    #[test]
    fn modified_buckets() {
        let now = SystemTime::now();
        let hour_ago = now - Duration::from_secs(3600);
        let year_ago = now - Duration::from_secs(365 * 86_400);
        assert_eq!(modified_key(Some(hour_ago), now).1, "Today");
        assert_eq!(modified_key(Some(year_ago), now).1, "Older");
        assert_eq!(modified_key(None, now).1, "Unknown date");
    }
}
