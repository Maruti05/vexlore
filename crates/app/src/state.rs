//! The explorer's view-model: navigation history, listing, selection and messages.
//!
//! Nothing here depends on GPUI, so the rules (history, selection, grouping,
//! stale-result handling) are covered by plain unit tests.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use vexlore_core::group::arrange;
use vexlore_core::{Entry, GroupBy, SortSpec, UserError};

/// Where the user is: the drive list ("This PC") or a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    ThisPc,
    Folder(PathBuf),
}

impl Location {
    /// The parent folder, or `ThisPc` above a drive root. `ThisPc` has no parent.
    #[must_use]
    pub fn parent(&self) -> Option<Location> {
        match self {
            Self::ThisPc => None,
            Self::Folder(path) => Some(match path.parent() {
                Some(parent) if !parent.as_os_str().is_empty() => {
                    Self::Folder(parent.to_path_buf())
                }
                _ => Self::ThisPc,
            }),
        }
    }

    /// Human-readable title for the address bar.
    #[must_use]
    pub fn title(&self) -> String {
        match self {
            Self::ThisPc => "This PC".to_owned(),
            Self::Folder(path) => path.display().to_string(),
        }
    }
}

/// Everything the explorer view needs to render and react.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct ExplorerState {
    pub location: Location,
    back: Vec<Location>,
    forward: Vec<Location>,
    pub entries: Arc<Vec<Entry>>,
    pub selected: BTreeSet<usize>,
    pub anchor: Option<usize>,
    pub cursor: Option<usize>,
    pub sort: SortSpec,
    pub group_by: GroupBy,
    pub show_hidden: bool,
    pub loading: bool,
    /// Incremented for every navigation so late results from old folders are ignored.
    pub generation: u64,
    /// Incremented whenever the rows change, so the cached list layout knows to rebuild.
    pub version: u64,
    pub error: Option<UserError>,
    pub search_mode: bool,
    pub search_results: Arc<Vec<Entry>>,
    pub search_running: bool,
    pub search_truncated: bool,
}

impl ExplorerState {
    #[must_use]
    pub fn new(sort: SortSpec, show_hidden: bool, group_by: GroupBy) -> Self {
        Self {
            location: Location::ThisPc,
            back: Vec::new(),
            forward: Vec::new(),
            entries: Arc::default(),
            selected: BTreeSet::new(),
            anchor: None,
            cursor: None,
            sort,
            group_by,
            show_hidden,
            loading: false,
            generation: 0,
            version: 0,
            error: None,
            search_mode: false,
            search_results: Arc::default(),
            search_running: false,
            search_truncated: false,
        }
    }

    /// Starts a navigation and returns the generation to match against the result.
    pub fn begin_navigation(&mut self, target: Location, record_history: bool) -> u64 {
        if record_history && target != self.location {
            self.back.push(self.location.clone());
            self.forward.clear();
        }
        self.location = target;
        self.entries = Arc::default();
        self.clear_selection();
        self.loading = true;
        self.error = None;
        self.generation += 1;
        self.version += 1;
        self.generation
    }

    /// Applies a listing if it still belongs to the current navigation.
    /// Returns `false` for stale results, which the caller should drop.
    pub fn apply_listing(
        &mut self,
        generation: u64,
        result: Result<Vec<Entry>, UserError>,
    ) -> bool {
        if generation != self.generation {
            return false;
        }
        self.loading = false;
        self.version += 1;
        match result {
            Ok(mut entries) => {
                if !self.show_hidden {
                    entries.retain(|e| !e.hidden);
                }
                arrange(&mut entries, self.sort, self.group_by, SystemTime::now());
                self.entries = Arc::new(entries);
                self.error = None;
            }
            Err(err) => {
                self.entries = Arc::default();
                self.error = Some(err);
            }
        }
        true
    }

    /// Replaces the visible listing in place, e.g. when drives are plugged in or
    /// removed. History and the navigation generation are left alone; selection
    /// is cleared because row indexes may have shifted.
    pub fn replace_entries(&mut self, mut entries: Vec<Entry>) {
        if !self.show_hidden {
            entries.retain(|e| !e.hidden);
        }
        arrange(&mut entries, self.sort, self.group_by, SystemTime::now());
        self.entries = Arc::new(entries);
        self.clear_selection();
        self.version += 1;
    }

    /// Pops the previous location and remembers the current one for "forward".
    pub fn take_back(&mut self) -> Option<Location> {
        let previous = self.back.pop()?;
        self.forward.push(self.location.clone());
        Some(previous)
    }

    /// Pops the next location and remembers the current one for "back".
    pub fn take_forward(&mut self) -> Option<Location> {
        let next = self.forward.pop()?;
        self.back.push(self.location.clone());
        Some(next)
    }

    #[must_use]
    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    #[must_use]
    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// The rows currently shown: search results in search mode, otherwise the listing.
    #[must_use]
    pub fn rows(&self) -> Arc<Vec<Entry>> {
        if self.search_mode { Arc::clone(&self.search_results) } else { Arc::clone(&self.entries) }
    }

    /// Re-arranges the visible rows after a sort or group change and clears the selection.
    pub fn resort(&mut self) {
        let now = SystemTime::now();
        arrange(Arc::make_mut(&mut self.entries), self.sort, self.group_by, now);
        arrange(Arc::make_mut(&mut self.search_results), self.sort, self.group_by, now);
        self.version += 1;
        self.clear_selection();
    }

    /// Ends search mode and drops its results.
    pub fn clear_search(&mut self) {
        self.search_results = Arc::default();
        self.search_mode = false;
        self.version += 1;
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }

    pub fn select_only(&mut self, index: usize) {
        self.selected.clear();
        self.selected.insert(index);
        self.anchor = Some(index);
        self.cursor = Some(index);
    }

    pub fn toggle(&mut self, index: usize) {
        if !self.selected.remove(&index) {
            self.selected.insert(index);
        }
        self.anchor = Some(index);
        self.cursor = Some(index);
    }

    pub fn select_range(&mut self, index: usize) {
        let anchor = self.anchor.unwrap_or(index);
        let (lo, hi) = if anchor <= index { (anchor, index) } else { (index, anchor) };
        self.selected = (lo..=hi).collect();
        self.cursor = Some(index);
    }

    pub fn select_all(&mut self) {
        self.selected = (0..self.rows().len()).collect();
    }

    /// Moves the keyboard cursor by `delta` rows (clamped), optionally extending the selection.
    /// Callers pass `±columns` for vertical moves in grid views.
    pub fn move_cursor(&mut self, delta: isize, extend: bool) {
        let len = self.rows().len();
        if len == 0 {
            return;
        }
        let current = self.cursor.unwrap_or(0).min(len - 1);
        let next = current.saturating_add_signed(delta).min(len - 1);
        if extend {
            self.select_range(next);
        } else {
            self.select_only(next);
        }
    }

    /// Entries currently selected, in display order.
    #[must_use]
    pub fn selected_entries(&self) -> Vec<Entry> {
        let rows = self.rows();
        self.selected.iter().filter_map(|&i| rows.get(i).cloned()).collect()
    }

    /// The single selected entry, if exactly one item is selected.
    #[must_use]
    pub fn single_selected(&self) -> Option<Entry> {
        if self.selected.len() != 1 {
            return None;
        }
        self.selected_entries().into_iter().next()
    }

    /// Index of the entry at `path` in the visible rows, if present.
    #[must_use]
    pub fn index_of(&self, path: &Path) -> Option<usize> {
        self.rows().iter().position(|e| e.path == path)
    }

    pub fn push_search_results(&mut self, mut batch: Vec<Entry>) {
        let results = Arc::make_mut(&mut self.search_results);
        results.append(&mut batch);
        arrange(results, self.sort, self.group_by, SystemTime::now());
        self.version += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vexlore_core::EntryKind;

    fn entry(name: &str) -> Entry {
        Entry {
            name: name.to_owned(),
            path: PathBuf::from(format!("C:\\t\\{name}")),
            kind: EntryKind::File,
            size: 1,
            modified: None,
            hidden: false,
        }
    }

    fn fresh() -> ExplorerState {
        ExplorerState::new(SortSpec::default(), false, GroupBy::None)
    }

    #[test]
    fn parent_of_drive_root_is_this_pc() {
        let root = Location::Folder(PathBuf::from("C:\\"));
        assert_eq!(root.parent(), Some(Location::ThisPc));
        assert_eq!(Location::ThisPc.parent(), None);
        let nested = Location::Folder(PathBuf::from("C:\\a\\b"));
        assert_eq!(nested.parent(), Some(Location::Folder(PathBuf::from("C:\\a"))));
    }

    #[test]
    fn history_back_and_forward() {
        let mut state = fresh();
        state.begin_navigation(Location::Folder(PathBuf::from("C:\\a")), true);
        state.begin_navigation(Location::Folder(PathBuf::from("C:\\b")), true);
        assert!(state.can_go_back());

        let back = state.take_back().expect("back target");
        assert_eq!(back, Location::Folder(PathBuf::from("C:\\a")));
        assert!(state.can_go_forward());
        let forward = state.take_forward().expect("forward target");
        assert_eq!(forward, Location::Folder(PathBuf::from("C:\\b")));
    }

    #[test]
    fn stale_listings_are_dropped() {
        let mut state = fresh();
        let first = state.begin_navigation(Location::Folder(PathBuf::from("C:\\a")), true);
        let _second = state.begin_navigation(Location::Folder(PathBuf::from("C:\\b")), true);
        assert!(!state.apply_listing(first, Ok(vec![entry("late.txt")])));
        assert!(state.entries.is_empty());
    }

    #[test]
    fn errors_are_stored_for_display() {
        let mut state = fresh();
        let generation = state.begin_navigation(Location::Folder(PathBuf::from("C:\\x")), true);
        let err = UserError::unexpected("Opening folder");
        assert!(state.apply_listing(generation, Err(err.clone())));
        assert_eq!(state.error, Some(err));
        assert!(!state.loading);
    }

    #[test]
    fn hidden_entries_are_filtered_unless_enabled() {
        let mut hidden = entry(".secret");
        hidden.hidden = true;
        let mut state = fresh();
        let generation = state.begin_navigation(Location::Folder(PathBuf::from("C:\\x")), false);
        state.apply_listing(generation, Ok(vec![entry("a"), hidden.clone()]));
        assert_eq!(state.entries.len(), 1);
        state.show_hidden = true;
        let generation = state.begin_navigation(Location::Folder(PathBuf::from("C:\\x")), false);
        state.apply_listing(generation, Ok(vec![entry("a"), hidden]));
        assert_eq!(state.entries.len(), 2);
    }

    #[test]
    fn range_and_cursor_selection() {
        let mut state = fresh();
        let generation = state.begin_navigation(Location::Folder(PathBuf::from("C:\\x")), false);
        state.apply_listing(generation, Ok(vec![entry("a"), entry("b"), entry("c"), entry("d")]));
        state.select_only(1);
        state.move_cursor(2, true);
        assert_eq!(state.selected.iter().copied().collect::<Vec<_>>(), [1, 2, 3]);
        state.move_cursor(10, false);
        assert_eq!(state.cursor, Some(3));
        assert_eq!(state.selected.len(), 1);
    }

    #[test]
    fn grouping_rearranges_rows_and_bumps_version() {
        let mut state = fresh();
        let generation = state.begin_navigation(Location::Folder(PathBuf::from("C:\\x")), false);
        state.apply_listing(generation, Ok(vec![entry("z.rs"), entry("a.py")]));
        let before = state.version;
        state.group_by = GroupBy::Type;
        state.resort();
        assert!(state.version > before);
        let names: Vec<_> = state.rows().iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, ["a.py", "z.rs"]);
    }

    #[test]
    fn vertical_grid_moves_use_column_stride() {
        let mut state = fresh();
        let generation = state.begin_navigation(Location::Folder(PathBuf::from("C:\\x")), false);
        let items: Vec<Entry> = (0..10).map(|i| entry(&format!("f{i}"))).collect();
        state.apply_listing(generation, Ok(items));
        state.select_only(0);
        state.move_cursor(4, false);
        assert_eq!(state.cursor, Some(4));
    }
}
