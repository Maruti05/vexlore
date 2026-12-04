//! Sorting for listings, including natural (numeric-aware) name ordering.

use crate::entry::Entry;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::iter::Peekable;
use std::str::Chars;

/// Column the listing is sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortKey {
    #[default]
    Name,
    Modified,
    Type,
    Size,
}

/// Full sort configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SortSpec {
    pub key: SortKey,
    pub descending: bool,
    pub folders_first: bool,
}

impl Default for SortSpec {
    fn default() -> Self {
        Self { key: SortKey::Name, descending: false, folders_first: true }
    }
}

/// Sorts `entries` in place according to `spec`.
///
/// Folders always stay in front when `folders_first` is set, regardless of
/// the sort direction.
pub fn sort_entries(entries: &mut [Entry], spec: SortSpec) {
    entries.sort_by(|a, b| {
        if spec.folders_first && a.is_dir() != b.is_dir() {
            return if a.is_dir() { Ordering::Less } else { Ordering::Greater };
        }
        let ordering = match spec.key {
            SortKey::Name => natural_cmp(&a.name, &b.name),
            SortKey::Modified => {
                a.modified.cmp(&b.modified).then_with(|| natural_cmp(&a.name, &b.name))
            }
            SortKey::Type => {
                a.type_label().cmp(&b.type_label()).then_with(|| natural_cmp(&a.name, &b.name))
            }
            SortKey::Size => a.size.cmp(&b.size).then_with(|| natural_cmp(&a.name, &b.name)),
        };
        if spec.descending { ordering.reverse() } else { ordering }
    });
}

/// Case-insensitive comparison where runs of digits compare by numeric value,
/// so `file2` sorts before `file10`.
#[must_use]
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut left = a.chars().peekable();
    let mut right = b.chars().peekable();
    loop {
        match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(l), Some(r)) if l.is_ascii_digit() && r.is_ascii_digit() => {
                let lhs = take_digits(&mut left);
                let rhs = take_digits(&mut right);
                let lhs = lhs.trim_start_matches('0');
                let rhs = rhs.trim_start_matches('0');
                let ordering = lhs.len().cmp(&rhs.len()).then_with(|| lhs.cmp(rhs));
                if ordering != Ordering::Equal {
                    return ordering;
                }
            }
            (Some(l), Some(r)) => {
                let l = lower(l);
                let r = lower(r);
                if l != r {
                    return l.cmp(&r);
                }
                left.next();
                right.next();
            }
        }
    }
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn take_digits(chars: &mut Peekable<Chars<'_>>) -> String {
    let mut digits = String::new();
    while let Some(&c) = chars.peek() {
        if !c.is_ascii_digit() {
            break;
        }
        digits.push(c);
        chars.next();
    }
    digits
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

    fn dir(name: &str) -> Entry {
        Entry { kind: EntryKind::Directory, ..file(name, 0) }
    }

    #[test]
    fn natural_order_handles_numbers() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("File", "file"), Ordering::Equal);
        assert_eq!(natural_cmp("a01", "a1"), Ordering::Equal);
    }

    #[test]
    fn folders_come_first_even_when_descending() {
        let mut items = vec![file("b.txt", 1), dir("zeta"), file("a.txt", 2)];
        let spec = SortSpec { descending: true, ..SortSpec::default() };
        sort_entries(&mut items, spec);
        assert_eq!(items[0].name, "zeta");
        assert_eq!(items[1].name, "b.txt");
        assert_eq!(items[2].name, "a.txt");
    }

    #[test]
    fn sorts_by_size() {
        let mut items = vec![file("a", 30), file("b", 10), file("c", 20)];
        let spec = SortSpec { key: SortKey::Size, folders_first: false, ..SortSpec::default() };
        sort_entries(&mut items, spec);
        let names: Vec<_> = items.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["b", "c", "a"]);
    }
}
