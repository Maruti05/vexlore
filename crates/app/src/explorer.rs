//! The main explorer view: layout, keyboard handling and file actions.
//!
//! Threading rule: nothing here blocks the UI thread. Listings, file
//! operations and searches run on background threads; results come back via
//! `cx.spawn` tasks that update this view.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, ClipboardItem, Context, CursorStyle, Div, Entity, FocusHandle, FontWeight,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Render, Subscription,
    Window, WindowAppearance, div, px, rgb, uniform_list,
};
use vexlore_core::error::{Severity, UserError, describe_io_error};
use vexlore_core::format::{human_size, human_time};
use vexlore_core::{Entry, EntryKind, Query, SortKey, SortSpec};
use vexlore_fs::ops::{self, OpError};
use vexlore_fs::places::{QuickLink, quick_access};
use vexlore_fs::shell;
use vexlore_search::{SearchEvent, SearchHandle, SearchRequest};

use crate::settings::{self, ColumnWidths, Settings, ThemeMode};
use crate::state::{ExplorerState, Location};
use crate::theme::{self, Palette};
use crate::ui::{icon, icon_button, section_label};

const SEARCH_LIMIT: usize = 5_000;
const ROW_HEIGHT: f32 = 36.;
const MIN_COLUMN: f32 = 72.;
const MAX_COLUMN: f32 = 1_200.;
const RESIZE_HANDLE: f32 = 6.;
const SIDEBAR_EXPANDED: f32 = 228.;
const SIDEBAR_COLLAPSED: f32 = 56.;
const SIDEBAR_ANIM: Duration = Duration::from_millis(220);
const ANIM_FRAME: Duration = Duration::from_millis(12);

/// Which text field currently receives typed characters.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Input {
    Search,
    Address,
    Rename(PathBuf),
}

/// The four resizable columns. Name is the widest; the filler takes leftover space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    Name,
    Modified,
    Kind,
    Size,
}

#[derive(Debug, Clone, Copy)]
struct Resize {
    column: Column,
    start_x: f32,
    start_width: f32,
}

#[derive(Debug, Clone)]
struct Clipboard {
    paths: Vec<PathBuf>,
    cut: bool,
}

struct ActiveSearch {
    id: u64,
    handle: SearchHandle,
}

pub struct Explorer {
    pub focus: FocusHandle,
    state: ExplorerState,
    quick: Vec<QuickLink>,
    drives: Vec<Entry>,
    input: Option<Input>,
    buffer: String,
    /// When set, the next typed character replaces the whole buffer (select-all emulation).
    buffer_selected: bool,
    clipboard: Option<Clipboard>,
    search: Option<ActiveSearch>,
    search_seq: u64,
    pending_select: Option<PathBuf>,
    rename_pending: bool,
    status: Option<String>,
    theme_mode: ThemeMode,
    appearance_sub: Option<Subscription>,
    columns: ColumnWidths,
    resize: Option<Resize>,
    sidebar_collapsed: bool,
    sidebar_width: f32,
    sidebar_anim: u64,
}

impl Explorer {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let settings = settings::load();
        let sidebar_width =
            if settings.sidebar_collapsed { SIDEBAR_COLLAPSED } else { SIDEBAR_EXPANDED };
        let mut this = Self {
            focus: cx.focus_handle(),
            state: ExplorerState::new(settings.sort, settings.show_hidden),
            quick: quick_access(),
            drives: Vec::new(),
            input: None,
            buffer: String::new(),
            buffer_selected: false,
            clipboard: None,
            search: None,
            search_seq: 0,
            pending_select: None,
            rename_pending: false,
            status: None,
            theme_mode: settings.theme,
            appearance_sub: None,
            columns: settings.columns,
            resize: None,
            sidebar_collapsed: settings.sidebar_collapsed,
            sidebar_width,
            sidebar_anim: 0,
        };
        this.navigate(Location::ThisPc, true, cx);
        this
    }

    /// Resolves the palette for this frame. In `System` mode it follows the
    /// Windows light/dark setting, and the view re-renders when that changes.
    fn palette(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Palette {
        if self.appearance_sub.is_none() {
            let weak = cx.entity().downgrade();
            self.appearance_sub = Some(window.observe_window_appearance(move |_, cx| {
                weak.update(cx, |_, cx| cx.notify()).ok();
            }));
        }
        let dark = match self.theme_mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        theme::palette(dark)
    }

    // ----- navigation -------------------------------------------------------

    fn navigate(&mut self, target: Location, record_history: bool, cx: &mut Context<Self>) {
        self.cancel_search();
        self.close_input();
        self.state.search_mode = false;
        self.state.search_results = Arc::default();
        self.status = None;
        let generation = self.state.begin_navigation(target.clone(), record_history);
        Self::load(generation, target, cx);
        cx.notify();
    }

    fn load(generation: u64, target: Location, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result =
                cx.background_executor().spawn(async move { load_location(&target) }).await;
            this.update(cx, |this, cx| this.finish_load(generation, result, cx)).ok();
        })
        .detach();
    }

    fn finish_load(
        &mut self,
        generation: u64,
        result: Result<Vec<Entry>, UserError>,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = &result {
            tracing::warn!(title = %err.title, "could not list location");
        }
        if let (Location::ThisPc, Ok(drives)) = (&self.state.location, &result) {
            self.drives.clone_from(drives);
        }
        if self.state.apply_listing(generation, result) {
            if let Some(path) = self.pending_select.take() {
                let rename = std::mem::take(&mut self.rename_pending);
                if let Some(index) = self.state.index_of(&path) {
                    self.state.select_only(index);
                    if rename {
                        self.start_rename(path);
                    }
                }
            }
        }
        cx.notify();
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        if let Some(target) = self.state.take_back() {
            self.navigate(target, false, cx);
        }
    }

    fn go_forward(&mut self, cx: &mut Context<Self>) {
        if let Some(target) = self.state.take_forward() {
            self.navigate(target, false, cx);
        }
    }

    fn go_up(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.state.location.parent() {
            self.navigate(parent, true, cx);
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let target = self.state.location.clone();
        self.navigate(target, false, cx);
    }

    /// Opens a row: navigates into folders, or asks Windows to open files.
    fn activate(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.state.rows().get(index).cloned() else {
            return;
        };
        if entry.is_dir() {
            self.navigate(Location::Folder(entry.path), true, cx);
        } else {
            match shell::open_path(&entry.path) {
                Ok(()) => self.status = Some(format!("Opened {}", entry.name)),
                Err(err) => self.report(describe_io_error(&err, "Opening file")),
            }
        }
        cx.notify();
    }

    fn click_row(
        &mut self,
        index: usize,
        double: bool,
        ctrl: bool,
        shift: bool,
        cx: &mut Context<Self>,
    ) {
        if double {
            self.activate(index, cx);
            return;
        }
        if ctrl {
            self.state.toggle(index);
        } else if shift {
            self.state.select_range(index);
        } else {
            self.state.select_only(index);
        }
        cx.notify();
    }

    fn set_sort(&mut self, key: SortKey, cx: &mut Context<Self>) {
        let current = self.state.sort;
        self.state.sort = if current.key == key {
            SortSpec { descending: !current.descending, ..current }
        } else {
            SortSpec { key, descending: false, ..current }
        };
        self.state.resort();
        self.persist_settings(cx);
        cx.notify();
    }

    fn toggle_hidden(&mut self, cx: &mut Context<Self>) {
        self.state.show_hidden = !self.state.show_hidden;
        self.status = Some(if self.state.show_hidden {
            "Showing hidden items".to_owned()
        } else {
            "Hiding hidden items".to_owned()
        });
        self.persist_settings(cx);
        self.refresh(cx);
    }

    fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        self.theme_mode = self.theme_mode.next();
        self.status = Some(format!("Theme: {}", theme_label(self.theme_mode)));
        self.persist_settings(cx);
        cx.notify();
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        let target = if self.sidebar_collapsed { SIDEBAR_COLLAPSED } else { SIDEBAR_EXPANDED };
        self.animate_sidebar(target, cx);
        self.persist_settings(cx);
    }

    /// Eases the sidebar width from its current value to `target` over
    /// `SIDEBAR_ANIM`, using ease-out cubic. A newer toggle cancels this tween.
    fn animate_sidebar(&mut self, target: f32, cx: &mut Context<Self>) {
        self.sidebar_anim += 1;
        let id = self.sidebar_anim;
        let from = self.sidebar_width;
        cx.spawn(async move |this, cx| {
            let start = Instant::now();
            loop {
                cx.background_executor().timer(ANIM_FRAME).await;
                let progress =
                    (start.elapsed().as_secs_f32() / SIDEBAR_ANIM.as_secs_f32()).min(1.0);
                let eased = 1.0 - (1.0 - progress).powi(3);
                let keep_going = this
                    .update(cx, |this, cx| {
                        if this.sidebar_anim != id {
                            return false;
                        }
                        this.sidebar_width = from + (target - from) * eased;
                        cx.notify();
                        progress < 1.0
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn begin_resize(&mut self, column: Column, x: f32) {
        let start_width = width_of(&self.columns, column);
        self.resize = Some(Resize { column, start_x: x, start_width });
    }

    fn drag_resize(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(resize) = self.resize else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.end_resize(cx);
            return;
        }
        let width = (resize.start_width + f32::from(event.position.x) - resize.start_x)
            .clamp(MIN_COLUMN, MAX_COLUMN);
        set_width(&mut self.columns, resize.column, width);
        cx.notify();
    }

    fn end_resize(&mut self, cx: &mut Context<Self>) {
        if self.resize.take().is_some() {
            self.persist_settings(cx);
            cx.notify();
        }
    }

    fn persist_settings(&self, cx: &mut Context<Self>) {
        let settings = Settings {
            show_hidden: self.state.show_hidden,
            sort: self.state.sort,
            theme: self.theme_mode,
            columns: self.columns,
            sidebar_collapsed: self.sidebar_collapsed,
        };
        cx.background_executor()
            .spawn(async move {
                if let Err(err) = settings::save(&settings) {
                    tracing::warn!(error = %err, "could not save settings");
                }
            })
            .detach();
    }

    // ----- text input (address bar, search box, rename) ----------------------

    fn close_input(&mut self) {
        self.input = None;
        self.buffer.clear();
        self.buffer_selected = false;
    }

    fn begin_address_input(&mut self, cx: &mut Context<Self>) {
        self.close_input();
        self.buffer = self.state.location.title();
        self.buffer_selected = true;
        self.input = Some(Input::Address);
        cx.notify();
    }

    fn begin_search_input(&mut self, cx: &mut Context<Self>) {
        match self.input {
            Some(Input::Search) => {}
            Some(_) => {
                self.buffer.clear();
            }
            None if !self.state.search_mode => self.buffer.clear(),
            None => {}
        }
        self.buffer_selected = false;
        self.input = Some(Input::Search);
        cx.notify();
    }

    fn start_rename(&mut self, path: PathBuf) {
        self.buffer =
            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.buffer_selected = true;
        self.input = Some(Input::Rename(path));
    }

    fn rename_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(entry) = self.state.single_selected() {
            self.start_rename(entry.path);
            cx.notify();
        }
    }

    fn cancel_input(&mut self, cx: &mut Context<Self>) {
        match self.input.take() {
            Some(Input::Search) => self.exit_search(cx),
            Some(_) => {
                self.buffer.clear();
                self.buffer_selected = false;
            }
            None => {}
        }
        cx.notify();
    }

    fn commit_input(&mut self, cx: &mut Context<Self>) {
        let Some(input) = self.input.take() else {
            return;
        };
        let text = std::mem::take(&mut self.buffer).trim().to_owned();
        self.buffer_selected = false;
        match input {
            Input::Search => {}
            Input::Address => {
                let target = if text.is_empty() || text.eq_ignore_ascii_case("this pc") {
                    Location::ThisPc
                } else {
                    Location::Folder(PathBuf::from(text.trim_matches('"')))
                };
                self.navigate(target, true, cx);
            }
            Input::Rename(path) => {
                let unchanged =
                    path.file_name().is_some_and(|n| n.to_string_lossy() == text.as_str());
                if !unchanged && !text.is_empty() {
                    Self::run_op(
                        "Rename",
                        move || ops::rename(&path, &text),
                        |this, new_path, _| this.pending_select = Some(new_path),
                        cx,
                    );
                }
            }
        }
        cx.notify();
    }

    fn on_buffer_changed(&mut self, cx: &mut Context<Self>) {
        if self.input == Some(Input::Search) {
            self.run_search(cx);
        }
        cx.notify();
    }

    // ----- search -------------------------------------------------------------

    fn exit_search(&mut self, cx: &mut Context<Self>) {
        self.cancel_search();
        self.close_input();
        self.state.search_mode = false;
        self.state.search_results = Arc::default();
        self.state.clear_selection();
        cx.notify();
    }

    fn cancel_search(&mut self) {
        if let Some(active) = self.search.take() {
            active.handle.cancel();
        }
        self.state.search_running = false;
    }

    fn run_search(&mut self, cx: &mut Context<Self>) {
        self.cancel_search();
        self.state.search_results = Arc::default();
        self.state.clear_selection();
        self.state.search_truncated = false;
        let query = Query::parse(&self.buffer);
        if query.is_empty() {
            self.state.search_mode = false;
            return;
        }
        let Location::Folder(root) = self.state.location.clone() else {
            self.state.search_mode = false;
            self.report(UserError::new(
                "Search needs a folder",
                "Open a drive or folder first, then search inside it.",
                Severity::Info,
            ));
            return;
        };
        self.state.search_mode = true;
        self.search_seq += 1;
        let id = self.search_seq;
        let handle = vexlore_search::start(SearchRequest {
            root,
            query,
            include_hidden: self.state.show_hidden,
            limit: SEARCH_LIMIT,
        });
        self.search = Some(ActiveSearch { id, handle });
        self.state.search_running = true;
        Self::poll_search(id, cx);
    }

    fn poll_search(id: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(30)).await;
                let keep_polling =
                    this.update(cx, |this, cx| this.drain_search(id, cx)).unwrap_or(false);
                if !keep_polling {
                    break;
                }
            }
        })
        .detach();
    }

    /// Moves streamed search results into the view. Returns `false` when the
    /// search has ended or was replaced, which stops the polling loop.
    fn drain_search(&mut self, id: u64, cx: &mut Context<Self>) -> bool {
        let Some(active) = self.search.as_ref() else {
            return false;
        };
        if active.id != id {
            return false;
        }
        let mut changed = false;
        let mut finished = false;
        loop {
            match active.handle.events.try_recv() {
                Ok(SearchEvent::Batch(batch)) => {
                    self.state.push_search_results(batch);
                    changed = true;
                }
                Ok(SearchEvent::Finished { truncated, .. }) => {
                    self.state.search_truncated = truncated;
                    finished = true;
                    break;
                }
                Ok(SearchEvent::Failed(message)) => {
                    self.state.error =
                        Some(UserError::new("Search stopped", message, Severity::Warning));
                    finished = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        if finished {
            self.search = None;
            self.state.search_running = false;
        }
        if changed || finished {
            cx.notify();
        }
        !finished
    }

    // ----- file operations ----------------------------------------------------

    /// Runs a file operation on a background thread, then reports and refreshes.
    /// The work closure must not touch the UI; `done` runs on the UI thread on success.
    fn run_op<T, W, D>(context: &'static str, work: W, done: D, cx: &mut Context<Self>)
    where
        T: Send + 'static,
        W: FnOnce() -> Result<T, OpError> + Send + 'static,
        D: FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    {
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move { work() }).await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(value) => done(this, value, cx),
                    Err(err) => this.report_op(context, &err),
                }
                this.refresh(cx);
            })
            .ok();
        })
        .detach();
    }

    fn selected_paths(&self) -> Vec<PathBuf> {
        self.state.selected_entries().into_iter().map(|e| e.path).collect()
    }

    fn delete_selected(&mut self, cx: &mut Context<Self>) {
        let paths = self.selected_paths();
        if paths.is_empty() {
            return;
        }
        let count = paths.len();
        Self::run_op(
            "Delete",
            move || {
                for path in &paths {
                    ops::move_to_trash(path)?;
                }
                Ok(count)
            },
            |this, count, _| {
                this.status = Some(format!("Moved {count} item(s) to the Recycle Bin"));
            },
            cx,
        );
    }

    fn copy_selected(&mut self, cut: bool) {
        let paths = self.selected_paths();
        if paths.is_empty() {
            return;
        }
        self.status =
            Some(format!("{} item(s) {}", paths.len(), if cut { "cut" } else { "copied" }));
        self.clipboard = Some(Clipboard { paths, cut });
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        let Location::Folder(dest) = self.state.location.clone() else {
            self.report(UserError::new(
                "Paste is not available here",
                "Open a drive or folder to paste into it.",
                Severity::Info,
            ));
            return;
        };
        let Some(clip) = self.clipboard.clone() else {
            return;
        };
        let cut = clip.cut;
        let paths = clip.paths;
        Self::run_op(
            "Paste",
            move || {
                for path in &paths {
                    if cut {
                        ops::move_into(path, &dest)?;
                    } else {
                        ops::copy_into(path, &dest)?;
                    }
                }
                Ok(paths.len())
            },
            move |this, count, _| {
                if cut {
                    this.clipboard = None;
                }
                this.status = Some(format!("Pasted {count} item(s)"));
            },
            cx,
        );
    }

    fn new_folder(&mut self, cx: &mut Context<Self>) {
        let Location::Folder(dir) = self.state.location.clone() else {
            self.report(UserError::new(
                "New folder is not available here",
                "Open a drive or folder first.",
                Severity::Info,
            ));
            return;
        };
        Self::run_op(
            "New folder",
            move || ops::create_folder(&dir, "New folder"),
            |this, path, _| {
                this.pending_select = Some(path);
                this.rename_pending = true;
            },
            cx,
        );
    }

    fn copy_path(&mut self, cx: &mut Context<Self>) {
        let paths = self.selected_paths();
        if paths.is_empty() {
            return;
        }
        let text = paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\r\n");
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.status = Some("Path copied to clipboard".to_owned());
        cx.notify();
    }

    fn open_terminal_here(&mut self) {
        if let Location::Folder(dir) = self.state.location.clone() {
            match shell::open_terminal(&dir) {
                Ok(()) => self.status = Some("Terminal opened".to_owned()),
                Err(err) => self.report(describe_io_error(&err, "Opening terminal")),
            }
        }
    }

    // ----- errors -------------------------------------------------------------

    fn report(&mut self, error: UserError) {
        tracing::warn!(title = %error.title, detail = %error.detail, "showing message");
        self.state.error = Some(error);
    }

    fn report_op(&mut self, context: &str, err: &OpError) {
        tracing::warn!(error = %err, operation = context, "file operation failed");
        let user = match err {
            OpError::Io { source, .. } => describe_io_error(source, context),
            OpError::InvalidName(name_error) => UserError::new(
                format!("{context}: invalid name"),
                name_error.to_string(),
                Severity::Warning,
            ),
            OpError::IntoItself(path) => UserError::new(
                format!("{context}: not allowed"),
                format!("{} cannot be placed inside itself.", path.display()),
                Severity::Warning,
            ),
            OpError::Trash(detail) => UserError::new(
                format!("{context}: Recycle Bin unavailable"),
                format!("{detail}\nNothing was deleted permanently."),
                Severity::Error,
            ),
        };
        self.state.error = Some(user);
    }

    // ----- keyboard -----------------------------------------------------------

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let key = keystroke.key.as_str();
        let mods = keystroke.modifiers;
        let (ctrl, shift, alt) = (mods.control, mods.shift, mods.alt);
        let typed = keystroke
            .key_char
            .as_deref()
            .filter(|t| !t.is_empty() && t.chars().all(|c| !c.is_control()));

        if self.input.is_some() {
            self.on_key_in_input(key, ctrl || mods.platform, typed, cx);
            return;
        }

        let handled = match (key, ctrl, shift, alt) {
            ("left", false, false, true) => {
                self.go_back(cx);
                true
            }
            ("right", false, false, true) => {
                self.go_forward(cx);
                true
            }
            ("up", false, false, true) | ("backspace", false, false, false) => {
                self.go_up(cx);
                true
            }
            ("up", false, extend, false) => {
                self.state.move_cursor(-1, extend);
                true
            }
            ("down", false, extend, false) => {
                self.state.move_cursor(1, extend);
                true
            }
            ("enter", false, false, false) => {
                if let Some(index) = self.state.cursor.or(self.state.anchor) {
                    self.activate(index, cx);
                }
                true
            }
            ("escape", false, false, false) => {
                if self.state.search_mode {
                    self.exit_search(cx);
                } else {
                    self.state.clear_selection();
                }
                true
            }
            ("f2", false, false, false) => {
                self.rename_selected(cx);
                true
            }
            ("f5", false, false, false) => {
                self.refresh(cx);
                true
            }
            ("delete", false, false, false) => {
                self.delete_selected(cx);
                true
            }
            ("a", true, false, false) => {
                self.state.select_all();
                true
            }
            ("c", true, false, false) => {
                self.copy_selected(false);
                true
            }
            ("x", true, false, false) => {
                self.copy_selected(true);
                true
            }
            ("v", true, false, false) => {
                self.paste(cx);
                true
            }
            ("n", true, true, false) => {
                self.new_folder(cx);
                true
            }
            ("c", true, true, false) => {
                self.copy_path(cx);
                true
            }
            ("t", true, false, false) => {
                self.open_terminal_here();
                true
            }
            ("b", true, false, false) => {
                self.toggle_sidebar(cx);
                true
            }
            ("f", true, false, false) => {
                self.begin_search_input(cx);
                true
            }
            ("l", true, false, false) => {
                self.begin_address_input(cx);
                true
            }
            ("h", true, false, false) => {
                self.toggle_hidden(cx);
                true
            }
            _ => false,
        };

        if !handled && !ctrl && !alt && !mods.platform {
            if let Some(text) = typed {
                self.begin_search_input(cx);
                self.buffer.push_str(text);
                self.on_buffer_changed(cx);
            }
        }
        cx.notify();
    }

    fn on_key_in_input(
        &mut self,
        key: &str,
        command: bool,
        typed: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        match key {
            "escape" => self.cancel_input(cx),
            "enter" => self.commit_input(cx),
            "backspace" => {
                if self.buffer_selected {
                    self.buffer.clear();
                    self.buffer_selected = false;
                } else {
                    self.buffer.pop();
                }
                self.on_buffer_changed(cx);
            }
            "a" if command => self.buffer_selected = true,
            _ => {
                if let (false, Some(text)) = (command, typed) {
                    if self.buffer_selected {
                        self.buffer.clear();
                        self.buffer_selected = false;
                    }
                    self.buffer.push_str(text);
                    self.on_buffer_changed(cx);
                }
            }
        }
        cx.notify();
    }
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette(window, cx);
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                this.on_key(event, cx);
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                this.drag_resize(event, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _window, cx| this.end_resize(cx)),
            )
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(p.bg))
            .text_color(rgb(p.text))
            .text_sm()
            .child(self.render_toolbar(p, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(p, cx))
                    .child(self.render_main(p, cx)),
            )
            .child(self.render_status(p))
    }
}

impl Explorer {
    fn render_toolbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let can_go_up = self.state.location.parent().is_some();
        let theme_icon = match self.theme_mode {
            ThemeMode::System => "monitor",
            ThemeMode::Light => "sun",
            ThemeMode::Dark => "moon",
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .h(px(52.))
            .px_3()
            .bg(rgb(p.surface))
            .border_b_1()
            .border_color(rgb(p.border))
            .child(icon_button(
                p,
                "toggle-sidebar",
                "panel-left",
                true,
                cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_sidebar(cx)),
            ))
            .child(div().w(px(6.)))
            .child(icon_button(
                p,
                "nav-back",
                "arrow-left",
                self.state.can_go_back(),
                cx.listener(|this, _: &ClickEvent, _, cx| this.go_back(cx)),
            ))
            .child(icon_button(
                p,
                "nav-forward",
                "arrow-right",
                self.state.can_go_forward(),
                cx.listener(|this, _: &ClickEvent, _, cx| this.go_forward(cx)),
            ))
            .child(icon_button(
                p,
                "nav-up",
                "arrow-up",
                can_go_up,
                cx.listener(|this, _: &ClickEvent, _, cx| this.go_up(cx)),
            ))
            .child(icon_button(
                p,
                "nav-refresh",
                "refresh-cw",
                true,
                cx.listener(|this, _: &ClickEvent, _, cx| this.refresh(cx)),
            ))
            .child(div().w(px(8.)))
            .child(self.render_address(p, cx))
            .child(icon_button(
                p,
                "theme-toggle",
                theme_icon,
                true,
                cx.listener(|this, _: &ClickEvent, _, cx| this.cycle_theme(cx)),
            ))
            .child(self.render_search_box(p, cx))
    }

    fn render_address(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.input == Some(Input::Address);
        let bar = div()
            .id("address")
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_1()
            .h(px(34.))
            .px_3()
            .rounded_md()
            .bg(rgb(p.surface_2))
            .border_1()
            .border_color(rgb(if editing { p.accent } else { p.border }))
            .overflow_hidden();

        if editing {
            let text = div()
                .flex_1()
                .min_w_0()
                .whitespace_nowrap()
                .overflow_hidden()
                .px_1()
                .rounded_sm()
                .when(self.buffer_selected, |d| d.bg(rgb(p.selected)))
                .child(format!("{}▏", self.buffer));
            return bar.child(icon("folder", p.icon_folder, 16.)).child(text).into_any_element();
        }

        let mut bar = bar.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.begin_address_input(cx);
        }));
        match &self.state.location {
            Location::ThisPc => {
                bar = bar
                    .child(icon("desktop", p.icon_drive, 16.))
                    .child(div().whitespace_nowrap().child("This PC"));
            }
            Location::Folder(path) => {
                for (index, (label, target)) in breadcrumbs(path).into_iter().enumerate() {
                    if index > 0 {
                        bar = bar.child(icon("chevron-right", p.text_dim, 12.));
                    }
                    let crumb = div()
                        .id(("crumb", index))
                        .px_1()
                        .rounded_sm()
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(p.hover)))
                        .child(label)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.navigate(Location::Folder(target.clone()), true, cx);
                        }));
                    bar = bar.child(crumb);
                }
            }
        }
        bar.into_any_element()
    }

    fn render_search_box(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.input == Some(Input::Search);
        let content = if self.buffer.is_empty() && !editing {
            div().text_color(rgb(p.text_dim)).child("Search  (ext:rs  size:>1mb  -draft)")
        } else {
            div().child(format!("{}{}", self.buffer, if editing { "▏" } else { "" }))
        };
        div()
            .id("search")
            .flex()
            .items_center()
            .gap_2()
            .w(px(320.))
            .h(px(34.))
            .px_3()
            .rounded_md()
            .bg(rgb(p.surface_2))
            .border_1()
            .border_color(rgb(if editing { p.accent } else { p.border }))
            .cursor_text()
            .overflow_hidden()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.begin_search_input(cx)))
            .child(icon("search", p.icon, 16.))
            .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().child(content))
            .when(self.state.search_running, |d| d.child(icon("refresh-cw", p.accent, 14.)))
    }

    /// The sidebar width is animated; labels are clipped by the sidebar's own
    /// overflow, so the collapsed state shows only the icons.
    fn render_sidebar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = self.sidebar_width < 120.;
        let mut sidebar = div()
            .flex()
            .flex_col()
            .w(px(self.sidebar_width))
            .h_full()
            .flex_none()
            .py_2()
            .px_2()
            .bg(rgb(p.sidebar))
            .border_r_1()
            .border_color(rgb(p.border))
            .overflow_hidden();
        sidebar = sidebar.child(section_or_divider(p, "Quick access", narrow));
        for (index, link) in self.quick.iter().enumerate() {
            sidebar = sidebar.child(self.sidebar_item(
                p,
                ("quick", index),
                link.label,
                link.icon,
                Location::Folder(link.path.clone()),
                cx,
            ));
        }
        sidebar = sidebar.child(section_or_divider(p, "Devices", narrow)).child(self.sidebar_item(
            p,
            ("this-pc", 0),
            "This PC",
            "desktop",
            Location::ThisPc,
            cx,
        ));
        for (index, drive) in self.drives.iter().enumerate() {
            sidebar = sidebar.child(self.sidebar_item(
                p,
                ("drive", index),
                &drive.name,
                "hard-drive",
                Location::Folder(drive.path.clone()),
                cx,
            ));
        }
        sidebar
    }

    fn sidebar_item(
        &self,
        p: Palette,
        id: (&'static str, usize),
        label: &str,
        icon_name: &str,
        target: Location,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active = self.state.location == target;
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .h(px(32.))
            .px_3()
            .rounded_md()
            .cursor_pointer()
            .when(active, |d| d.bg(rgb(p.selected)))
            .hover(|s| s.bg(rgb(p.hover)))
            .child(icon(icon_name, if active { p.accent } else { p.icon }, 16.))
            .child(div().min_w_0().overflow_hidden().whitespace_nowrap().child(label.to_owned()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.navigate(target.clone(), true, cx);
            }))
    }

    fn render_main(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.state.rows();
        let mut main = div().flex().flex_col().flex_1().min_w_0().h_full().overflow_hidden();
        if let Some(error) = &self.state.error {
            main = main.child(Self::render_banner(p, error, cx));
        }
        main = main.child(self.render_header(p, cx));
        if rows.is_empty() {
            main.child(self.render_empty(p))
        } else {
            main.child(self.render_list(p, rows, cx))
        }
    }

    fn render_banner(p: Palette, error: &UserError, cx: &mut Context<Self>) -> impl IntoElement {
        let color = match error.severity {
            Severity::Error => p.danger,
            Severity::Warning => p.warning,
            Severity::Info => p.accent,
        };
        div()
            .flex()
            .items_start()
            .gap_3()
            .mx_3()
            .mt_3()
            .p_3()
            .rounded_lg()
            .bg(rgb(p.surface_2))
            .border_1()
            .border_color(rgb(color))
            .child(icon("alert-triangle", color, 18.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(error.title.clone()))
                    .child(div().text_color(rgb(p.text_muted)).child(error.detail.clone())),
            )
            .child(icon_button(
                p,
                "banner-dismiss",
                "x",
                true,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.state.error = None;
                    cx.notify();
                }),
            ))
    }

    /// Header and rows use the same fixed widths, so columns always line up.
    fn render_header(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .h(px(32.))
            .px_3()
            .border_b_1()
            .border_color(rgb(p.border))
            .child(self.header_cell(p, "col-name", "Name", SortKey::Name, Column::Name, cx))
            .child(self.header_cell(
                p,
                "col-modified",
                "Modified",
                SortKey::Modified,
                Column::Modified,
                cx,
            ))
            .child(self.header_cell(p, "col-type", "Type", SortKey::Type, Column::Kind, cx))
            .child(self.header_cell(p, "col-size", "Size", SortKey::Size, Column::Size, cx))
            .child(div().flex_1())
    }

    fn header_cell(
        &self,
        p: Palette,
        id: &'static str,
        label: &'static str,
        key: SortKey,
        column: Column,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active = self.state.sort.key == key;
        let arrow = if self.state.sort.descending { "arrow-down" } else { "arrow-up" };
        let mut sort_label = div()
            .id(id)
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_1()
            .overflow_hidden()
            .cursor_pointer()
            .text_xs()
            .text_color(rgb(if active { p.text } else { p.text_muted }))
            .hover(|s| s.text_color(rgb(p.text)))
            .child(label)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.set_sort(key, cx)));
        if active {
            sort_label = sort_label.child(icon(arrow, p.text, 12.));
        }
        let handle = div()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(px(RESIZE_HANDLE))
            .cursor(CursorStyle::ResizeLeftRight)
            .hover(|s| s.bg(rgb(p.accent)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, _| {
                    this.begin_resize(column, f32::from(event.position.x));
                }),
            );
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h_full()
            .w(px(width_of(&self.columns, column)))
            .pr(px(RESIZE_HANDLE))
            .child(sort_label)
            .child(handle)
    }

    fn render_empty(&self, p: Palette) -> impl IntoElement + use<> {
        let message = if self.state.loading {
            "Loading…"
        } else if self.state.search_mode && self.state.search_running {
            "Searching…"
        } else if self.state.search_mode {
            "No matches. Try a shorter word, or check the operators you used."
        } else if self.state.error.is_some() {
            "This location could not be opened."
        } else if self.state.location == Location::ThisPc {
            "No drives were found."
        } else {
            "This folder is empty."
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_3()
            .child(icon("folder", p.text_dim, 40.))
            .child(div().text_color(rgb(p.text_muted)).child(message))
    }

    fn render_list(
        &self,
        p: Palette,
        rows: Arc<Vec<Entry>>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity();
        let style = RowStyle {
            p,
            columns: self.columns,
            search_mode: self.state.search_mode,
            needle: Query::parse(&self.buffer).includes.first().cloned().unwrap_or_default(),
        };
        let selected = self.state.selected.clone();
        let count = rows.len();
        uniform_list("file-rows", count, move |range, _window, _cx| {
            range
                .map(|index| {
                    row(&rows[index], index, selected.contains(&index), &style, view.clone())
                })
                .collect()
        })
        .flex_1()
        .w_full()
    }

    fn render_status(&self, p: Palette) -> impl IntoElement + use<> {
        let rows = self.state.rows();
        let mut parts = vec![format!("{} items", rows.len())];
        if !self.state.selected.is_empty() {
            let bytes: u64 = self
                .state
                .selected
                .iter()
                .filter_map(|&i| rows.get(i))
                .filter(|e| !e.is_dir())
                .map(|e| e.size)
                .sum();
            parts.push(format!("{} selected", self.state.selected.len()));
            if bytes > 0 {
                parts.push(human_size(bytes));
            }
        }
        if self.state.show_hidden {
            parts.push("hidden items shown".to_owned());
        }
        if self.state.search_running {
            parts.push("searching…".to_owned());
        }
        if self.state.search_truncated {
            parts.push(format!("showing first {SEARCH_LIMIT} matches"));
        }
        if self.state.loading {
            parts.push("loading…".to_owned());
        }
        if let Some(status) = &self.status {
            parts.push(status.clone());
        }
        div()
            .flex()
            .items_center()
            .h(px(28.))
            .px_3()
            .bg(rgb(p.sidebar))
            .border_t_1()
            .border_color(rgb(p.border))
            .text_xs()
            .text_color(rgb(p.text_muted))
            .overflow_hidden()
            .whitespace_nowrap()
            .child(parts.join("   ·   "))
    }
}

/// Per-frame data shared by every visible row.
#[derive(Clone)]
struct RowStyle {
    p: Palette,
    columns: ColumnWidths,
    search_mode: bool,
    needle: String,
}

fn row(
    entry: &Entry,
    index: usize,
    selected: bool,
    style: &RowStyle,
    view: Entity<Explorer>,
) -> impl IntoElement + use<> {
    let p = style.p;
    let cols = style.columns;
    let parent = entry.path.parent().map(|p| p.display().to_string()).unwrap_or_default();

    let mut details = div().flex().flex_col().flex_1().min_w_0().child(highlight(
        &entry.name,
        &style.needle,
        p.accent,
    ));
    if style.search_mode {
        details = details.child(
            div()
                .text_xs()
                .text_color(rgb(p.text_dim))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(parent),
        );
    }

    div()
        .id(("row", index))
        .flex()
        .items_center()
        .w_full()
        .h(px(ROW_HEIGHT))
        .px_3()
        .cursor_pointer()
        .when(selected, |d| d.bg(rgb(p.selected)))
        .hover(|s| s.bg(rgb(p.hover)))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_3()
                .w(px(cols.name))
                .min_w_0()
                .overflow_hidden()
                .child(icon(icon_for(entry), color_for(entry, &p), 18.))
                .child(details),
        )
        .child(
            div()
                .w(px(cols.modified))
                .flex_none()
                .pr_3()
                .text_color(rgb(p.text_muted))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(human_time(entry.modified)),
        )
        .child(
            div()
                .w(px(cols.kind))
                .flex_none()
                .pr_3()
                .text_color(rgb(p.text_muted))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(entry.type_label()),
        )
        .child(
            div()
                .w(px(cols.size))
                .flex_none()
                .flex()
                .justify_end()
                .text_color(rgb(p.text_muted))
                .child(if entry.is_dir() { "—".to_owned() } else { human_size(entry.size) }),
        )
        .child(div().flex_1())
        .on_click(move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
            let modifiers = window.modifiers();
            let double = event.click_count() >= 2;
            view.update(cx, |this, cx| {
                this.click_row(index, double, modifiers.control, modifiers.shift, cx);
            });
        })
}

fn section_or_divider(p: Palette, label: &str, narrow: bool) -> Div {
    if narrow { div().h(px(1.)).mx_2().my_2().bg(rgb(p.border)) } else { section_label(p, label) }
}

fn width_of(columns: &ColumnWidths, column: Column) -> f32 {
    match column {
        Column::Name => columns.name,
        Column::Modified => columns.modified,
        Column::Kind => columns.kind,
        Column::Size => columns.size,
    }
}

fn set_width(columns: &mut ColumnWidths, column: Column, width: f32) {
    match column {
        Column::Name => columns.name = width,
        Column::Modified => columns.modified = width,
        Column::Kind => columns.kind = width,
        Column::Size => columns.size = width,
    }
}

fn theme_label(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::System => "follow Windows",
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
    }
}

/// Loads a location. Runs on a background thread.
fn load_location(target: &Location) -> Result<Vec<Entry>, UserError> {
    match target {
        Location::ThisPc => Ok(vexlore_fs::list_drives()),
        Location::Folder(path) => {
            vexlore_fs::list_dir(path).map_err(|err| describe_io_error(&err, "Opening folder"))
        }
    }
}

/// Splits a path into clickable `(label, path)` segments, from the root down.
fn breadcrumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut parts: Vec<&Path> = path.ancestors().filter(|p| !p.as_os_str().is_empty()).collect();
    parts.reverse();
    parts
        .into_iter()
        .map(|part| {
            let label = part.file_name().map_or_else(
                || part.display().to_string().trim_end_matches('\\').to_owned(),
                |name| name.to_string_lossy().into_owned(),
            );
            (label, part.to_path_buf())
        })
        .collect()
}

fn highlight(name: &str, needle: &str, accent: u32) -> Div {
    let line = div().flex().whitespace_nowrap().overflow_hidden();
    match find_ci(name, needle) {
        Some((start, end)) => line
            .child(name[..start].to_owned())
            .child(
                div()
                    .text_color(rgb(accent))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name[start..end].to_owned()),
            )
            .child(name[end..].to_owned()),
        None => line.child(name.to_owned()),
    }
}

/// Case-insensitive position of `needle` (already lower-case) in `haystack`.
fn find_ci(haystack: &str, needle: &str) -> Option<(usize, usize)> {
    if needle.is_empty() {
        return None;
    }
    let lower = haystack.to_lowercase();
    if lower.len() != haystack.len() {
        return None;
    }
    let start = lower.find(needle)?;
    let end = start + needle.len();
    (haystack.is_char_boundary(start) && haystack.is_char_boundary(end)).then_some((start, end))
}

fn icon_for(entry: &Entry) -> &'static str {
    match entry.kind {
        EntryKind::Drive => "hard-drive",
        EntryKind::Directory => "folder",
        EntryKind::Symlink => "link",
        EntryKind::File => match entry.extension().as_deref() {
            Some(
                "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tif" | "tiff"
                | "heic",
            ) => "image",
            Some("mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac") => "music",
            Some("mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm") => "video",
            Some("zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz") => "archive",
            Some("exe" | "msi" | "msix" | "appx") => "package",
            Some(
                "rs" | "toml" | "js" | "ts" | "tsx" | "jsx" | "py" | "go" | "c" | "h" | "cpp"
                | "cs" | "java" | "json" | "yaml" | "yml" | "html" | "css" | "sh" | "ps1" | "bat",
            ) => "file-code",
            Some(
                "txt" | "md" | "pdf" | "doc" | "docx" | "rtf" | "odt" | "csv" | "xls" | "xlsx"
                | "ppt" | "pptx" | "log",
            ) => "file-text",
            _ => "file",
        },
    }
}

fn color_for(entry: &Entry, p: &Palette) -> u32 {
    match entry.kind {
        EntryKind::Drive => p.icon_drive,
        EntryKind::Directory => p.icon_folder,
        _ => match icon_for(entry) {
            "image" | "music" | "video" => p.icon_media,
            "file-code" => p.icon_code,
            _ => p.icon,
        },
    }
}
