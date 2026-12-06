//! The main explorer view: state, keyboard handling and file actions.
//!
//! Layout lives in `chrome` (toolbars, menus, sidebar, status bar) and
//! `content` (the virtualised file area).
//!
//! Threading rule: nothing here blocks the UI thread. Listings, file
//! operations and searches run on background threads; results come back via
//! `cx.spawn` tasks that update this view.

mod chrome;
mod content;
mod context;
mod dialogs;
mod quick;
mod settings_page;
mod smart;
mod tags;
mod terminal;
mod undo;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant, SystemTime};

use gpui::prelude::*;
use gpui::{
    AnyWindowHandle, ClipboardItem, Context, FocusHandle, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Render, ScrollStrategy, Subscription,
    UniformListScrollHandle, Window, WindowAppearance, WindowBackgroundAppearance, div,
    linear_color_stop, linear_gradient, px, rgba,
};
use vexlore_core::error::{Severity, UserError, describe_io_error};
use vexlore_core::{Entry, GroupBy, Query, SortKey, SortSpec, TagIndex};
use vexlore_fs::DriveSpace;
use vexlore_fs::ops::{self, OpError};
use vexlore_fs::places::{QuickLink, quick_access};
use vexlore_fs::shell;
use vexlore_search::{SearchEvent, SearchHandle, SearchRequest};

use self::content::Layout;
use crate::settings::{self, ColumnWidths, Settings, ShellKind, SmartFolder, ThemeMode, ViewMode};
use crate::state::{ExplorerState, Location};
use crate::theme::{self, Palette};

const SEARCH_LIMIT: usize = 5_000;
const MIN_COLUMN: f32 = 72.;
const MAX_COLUMN: f32 = 1_200.;
const SIDEBAR_COLLAPSED: f32 = 56.;
const SIDEBAR_EXPANDED_MIN: f32 = 196.;
const SIDEBAR_EXPANDED_MAX: f32 = 260.;
const SEARCH_MIN: f32 = 190.;
const SEARCH_MAX: f32 = 380.;
/// Below this window width the sidebar folds away so the files keep room.
const SIDEBAR_AUTO_COLLAPSE: f32 = 760.;
const SIDEBAR_ANIM: Duration = Duration::from_millis(260);
/// Shorter tween while dragging a window edge, so it tracks the pointer.
const RESIZE_ANIM: Duration = Duration::from_millis(120);
const ANIM_FRAME: Duration = Duration::from_millis(8);
/// How often drives are re-probed so USB sticks and SD cards appear on their own.
const DEVICE_POLL: Duration = Duration::from_secs(3);

/// The text a keystroke inserts into a text field.
///
/// GPUI reports the space bar as the named key `space` without a `key_char`,
/// so it needs an explicit fallback; letters and symbols arrive in `key_char`.
fn typed_text<'a>(key: &str, key_char: Option<&'a str>, command: bool) -> Option<&'a str> {
    key_char
        .filter(|text| !text.is_empty() && text.chars().all(|c| !c.is_control()))
        .or_else(|| (key == "space" && !command).then_some(" "))
}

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

/// The command-bar dropdowns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Sort,
    Group,
    View,
}

/// A choice made in a dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Sort(SortKey),
    Descending(bool),
    Group(GroupBy),
    View(ViewMode),
}

/// Inputs that decide the line layout. When any changes, the layout is rebuilt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LayoutKey {
    version: u64,
    columns: usize,
    view: ViewMode,
    group: GroupBy,
    search: bool,
    len: usize,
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

/// What a paste actually produced, so undo and verify-copy can use exact paths.
struct PasteOutcome {
    moved: Vec<(PathBuf, PathBuf)>,
    copied: Vec<(PathBuf, PathBuf)>,
    verify: Vec<dialogs::CopyPair>,
}

#[allow(clippy::struct_excessive_bools)]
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
    /// Animated width of the search box; follows the window width.
    search_w: f32,
    /// Generation counter for the shared layout tween.
    layout_anim: u64,
    bounds_sub: Option<Subscription>,
    /// Tracks whether the window is narrow enough to auto-collapse the sidebar.
    auto_sidebar: bool,
    /// A narrow-window click opens the sidebar until the breakpoint is crossed again.
    sidebar_override: bool,
    view: ViewMode,
    open_menu: Option<Menu>,
    scroll: UniformListScrollHandle,
    layout: Option<(LayoutKey, Arc<Layout>)>,
    grid_columns: usize,
    page_lines: usize,
    pending_scroll: bool,
    last_cursor: Option<usize>,
    /// Paths waiting for the user to confirm a delete.
    confirm_delete: Option<Vec<PathBuf>>,
    /// Four standout additions: context menu, quick search, terminal, checksums.
    context_menu: Option<context::ContextMenu>,
    last_copy: Option<Vec<dialogs::CopyPair>>,
    checksum: Option<dialogs::ChecksumDialog>,
    verify: Option<dialogs::VerifyDialog>,
    terminal: Option<terminal::Terminal>,
    terminal_shell: ShellKind,
    terminal_focused: bool,
    terminal_height: f32,
    terminal_gen: u64,
    quick_search: Option<quick::QuickSearch>,
    pinned: Vec<PathBuf>,
    /// Kept alive for the lifetime of the view so the hotkey stays registered.
    #[allow(dead_code)]
    hotkey_manager: Option<global_hotkey::GlobalHotKeyManager>,
    hotkey: Option<global_hotkey::hotkey::HotKey>,
    hotkey_watch: bool,
    window_handle: Option<AnyWindowHandle>,
    viewport_w: f32,
    viewport_h: f32,
    /// User glass preferences, mirrored from settings for instant palette changes.
    glass: bool,
    glass_opacity: f32,
    /// Last appearance pushed to the platform; avoids calling DWM every frame.
    applied_glass: Option<bool>,
    settings_open: bool,
    /// Capacity bars for the sidebar drives, keyed by upper-case letter.
    drive_space: HashMap<char, DriveSpace>,
    /// Tags and colour labels, shared with the search worker.
    tags: Arc<TagIndex>,
    tag_dialog: Option<tags::TagDialog>,
    smart_folders: Vec<SmartFolder>,
    smart_dialog: Option<smart::SmartDialog>,
    active_smart: Option<usize>,
    active_color: Option<vexlore_core::ColorLabel>,
    undo_stack: Vec<undo::UndoAction>,
}

impl Explorer {
    pub fn new(start: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let settings = settings::load();
        let sidebar_width = if settings.sidebar_collapsed {
            SIDEBAR_COLLAPSED
        } else {
            expanded_sidebar_width(1200.)
        };
        // Must run on the thread that pumps Windows messages (the main thread).
        let (hotkey_manager, hotkey, hotkey_error) = Self::install_hotkey();
        let mut this = Self {
            focus: cx.focus_handle(),
            state: ExplorerState::new(settings.sort, settings.show_hidden, settings.group_by),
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
            search_w: 320.,
            layout_anim: 0,
            bounds_sub: None,
            auto_sidebar: false,
            sidebar_override: false,
            view: settings.view,
            open_menu: None,
            scroll: UniformListScrollHandle::new(),
            layout: None,
            grid_columns: 1,
            page_lines: 10,
            pending_scroll: false,
            last_cursor: None,
            confirm_delete: None,
            context_menu: None,
            last_copy: None,
            checksum: None,
            verify: None,
            terminal: None,
            terminal_shell: settings.terminal_shell,
            terminal_focused: false,
            terminal_height: 260.,
            terminal_gen: 0,
            quick_search: None,
            pinned: settings.pinned.clone(),
            hotkey_manager,
            hotkey,
            hotkey_watch: false,
            window_handle: None,
            viewport_w: 1200.,
            viewport_h: 780.,
            glass: settings.glass,
            glass_opacity: settings.glass_opacity,
            applied_glass: None,
            settings_open: false,
            drive_space: HashMap::new(),
            tags: Arc::new(crate::metadata::load()),
            tag_dialog: None,
            smart_folders: settings.smart_folders.clone(),
            smart_dialog: None,
            active_smart: None,
            active_color: None,
            undo_stack: Vec::new(),
        };
        let start = start.filter(|path| path.is_dir()).map_or(Location::ThisPc, Location::Folder);
        this.navigate(start, true, cx);
        if let Some(message) = hotkey_error {
            this.status = Some(message);
        }
        Self::watch_devices(cx);
        this
    }

    /// Re-probes drives in the background so external drives and SD cards show
    /// up (and disappear) without restarting. The scan never blocks the UI.
    fn watch_devices(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let (drives, spaces) = cx
                    .background_executor()
                    .spawn(async { (vexlore_fs::list_drives(), vexlore_fs::drive_spaces()) })
                    .await;
                if this
                    .update(cx, |this, cx| {
                        this.sync_drives(drives, cx);
                        this.sync_spaces(spaces, cx);
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(DEVICE_POLL).await;
            }
        })
        .detach();
    }

    /// Updates drive capacity bars; notifies only when a value actually moved.
    fn sync_spaces(&mut self, spaces: HashMap<char, DriveSpace>, cx: &mut Context<Self>) {
        if self.drive_space == spaces {
            return;
        }
        self.drive_space = spaces;
        cx.notify();
    }

    /// Applies a drive rescan. Only a real connect/disconnect changes anything,
    /// so idle polls cost nothing and never disturb the current selection.
    fn sync_drives(&mut self, drives: Vec<Entry>, cx: &mut Context<Self>) {
        // Before the first listing lands, `drives` is still empty. Let that
        // listing seed it, so the startup poll cannot race with it and churn
        // the view.
        if self.drives.is_empty() && self.state.loading {
            return;
        }
        let same = self.drives.len() == drives.len()
            && self.drives.iter().zip(&drives).all(|(old, new)| old.path == new.path);
        if same {
            return;
        }
        self.drives.clone_from(&drives);
        if self.state.location == Location::ThisPc && !self.state.search_mode {
            self.state.replace_entries(drives);
        }
        cx.notify();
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
        theme::palette(dark).glass(self.glass, self.glass_opacity)
    }

    /// Returns the cached line layout, rebuilding it only when rows, view or columns changed.
    fn ensure_layout(&mut self, columns: usize) -> Arc<Layout> {
        let rows = self.state.rows();
        let key = LayoutKey {
            version: self.state.version,
            columns,
            view: self.view,
            group: self.state.group_by,
            search: self.state.search_mode,
            len: rows.len(),
        };
        if let Some((cached, layout)) = &self.layout
            && *cached == key
        {
            return Arc::clone(layout);
        }
        let per_line = if self.view.is_grid() { columns } else { 1 };
        let layout =
            Arc::new(Layout::build(&rows, self.state.group_by, per_line, SystemTime::now()));
        self.layout = Some((key, Arc::clone(&layout)));
        layout
    }

    // ----- navigation -------------------------------------------------------

    fn navigate(&mut self, target: Location, record_history: bool, cx: &mut Context<Self>) {
        self.active_smart = None;
        self.active_color = None;
        self.cancel_search();
        self.close_input();
        self.state.clear_search();
        self.status = None;
        self.last_cursor = None;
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
        if self.state.apply_listing(generation, result)
            && let Some(path) = self.pending_select.take()
        {
            let rename = std::mem::take(&mut self.rename_pending);
            if let Some(index) = self.state.index_of(&path) {
                self.state.select_only(index);
                self.pending_scroll = true;
                if rename {
                    self.start_rename(path);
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
        if matches!(self.input, Some(Input::Rename(_))) {
            self.commit_input(cx);
        }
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
        self.last_cursor = self.state.cursor;
        cx.notify();
    }

    /// Header click: sort by `key`, or reverse the direction if it is already the sort key.
    fn set_sort(&mut self, key: SortKey, cx: &mut Context<Self>) {
        let current = self.state.sort;
        self.state.sort =
            SortSpec { key, descending: current.key == key && !current.descending, ..current };
        self.state.resort();
        self.persist_settings(cx);
        cx.notify();
    }

    fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.open_menu = if self.open_menu == Some(menu) { None } else { Some(menu) };
        cx.notify();
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.open_menu.take().is_some() {
            cx.notify();
        }
    }

    /// Applies a dropdown choice and closes the menu.
    fn apply_menu(&mut self, action: MenuAction, cx: &mut Context<Self>) {
        match action {
            MenuAction::Sort(key) => {
                self.state.sort = SortSpec { key, ..self.state.sort };
                self.state.resort();
            }
            MenuAction::Descending(descending) => {
                self.state.sort.descending = descending;
                self.state.resort();
            }
            MenuAction::Group(group) => {
                self.state.group_by = group;
                self.state.resort();
            }
            MenuAction::View(view) => {
                self.view = view;
                self.pending_scroll = true;
            }
        }
        self.open_menu = None;
        self.persist_settings(cx);
        cx.notify();
    }

    fn set_view(&mut self, view: ViewMode, cx: &mut Context<Self>) {
        self.apply_menu(MenuAction::View(view), cx);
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
        if self.auto_sidebar && !self.sidebar_override {
            // At narrow widths the toggle opens the sidebar as a temporary drawer.
            self.sidebar_override = true;
            self.sidebar_collapsed = false;
        } else {
            self.sidebar_collapsed = !self.sidebar_collapsed;
            self.sidebar_override = false;
        }
        let target = self.sidebar_target(self.viewport_w);
        self.animate_layout(search_width_for(self.viewport_w), target, SIDEBAR_ANIM, cx);
        self.persist_settings(cx);
    }

    /// Where the sidebar should sit for the current width and user preference.
    fn sidebar_target(&self, viewport: f32) -> f32 {
        if self.sidebar_collapsed || (self.auto_sidebar && !self.sidebar_override) {
            SIDEBAR_COLLAPSED
        } else {
            expanded_sidebar_width(viewport)
        }
    }

    /// Eases the search box and sidebar to new widths after a window resize or
    /// a sidebar toggle, using ease-out cubic. A newer change cancels the tween.
    fn animate_layout(
        &mut self,
        search_target: f32,
        sidebar_target: f32,
        duration: Duration,
        cx: &mut Context<Self>,
    ) {
        if (self.search_w - search_target).abs() < 0.5
            && (self.sidebar_width - sidebar_target).abs() < 0.5
        {
            self.search_w = search_target;
            self.sidebar_width = sidebar_target;
            return;
        }
        self.layout_anim += 1;
        let id = self.layout_anim;
        let (search_from, sidebar_from) = (self.search_w, self.sidebar_width);
        cx.spawn(async move |this, cx| {
            let start = Instant::now();
            loop {
                cx.background_executor().timer(ANIM_FRAME).await;
                let progress = (start.elapsed().as_secs_f32() / duration.as_secs_f32()).min(1.0);
                let eased = progress * progress * (3.0 - 2.0 * progress);
                let keep_going = this
                    .update(cx, |this, cx| {
                        if this.layout_anim != id {
                            return false;
                        }
                        this.search_w = search_from + (search_target - search_from) * eased;
                        this.sidebar_width = sidebar_from + (sidebar_target - sidebar_from) * eased;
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

    /// Keeps the layout in step with window resizes. Registered once from
    /// `render`; the first callback arrives on the next real bounds change.
    fn watch_bounds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.bounds_sub.is_some() {
            return;
        }
        self.bounds_sub = Some(cx.observe_window_bounds(window, |this, window, cx| {
            let size = window.viewport_size();
            let width = f32::from(size.width);
            let height = f32::from(size.height);
            if (width - this.viewport_w).abs() < 0.5 && (height - this.viewport_h).abs() < 0.5 {
                return;
            }
            this.viewport_w = width;
            this.viewport_h = height;
            let auto = width < SIDEBAR_AUTO_COLLAPSE;
            if auto != this.auto_sidebar {
                this.auto_sidebar = auto;
                this.sidebar_override = false;
            }
            let sidebar = this.sidebar_target(width);
            this.animate_layout(search_width_for(width), sidebar, RESIZE_ANIM, cx);
        }));
    }

    /// Fits the Details columns to the current window so the table never clips.
    fn fitted_columns(&self) -> (ColumnWidths, ColumnVisibility) {
        let available = (self.viewport_w - self.sidebar_width - 26.).max(240.);
        fit_columns(self.columns, available)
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
            view: self.view,
            group_by: self.state.group_by,
            pinned: self.pinned.clone(),
            terminal_shell: self.terminal_shell,
            glass: self.glass,
            glass_opacity: self.glass_opacity,
            smart_folders: self.smart_folders.clone(),
        };
        cx.background_executor()
            .spawn(async move {
                if let Err(err) = settings::save(&settings) {
                    tracing::warn!(error = %err, "could not save settings");
                }
            })
            .detach();
    }

    // ----- keyboard cursor -------------------------------------------------

    /// Moves the cursor by `dx` columns and `dy` rows. In Details view there is one column.
    fn move_cursor_by(&mut self, dx: isize, dy: isize, extend: bool, cx: &mut Context<Self>) {
        let columns = isize::try_from(self.grid_columns).unwrap_or(1);
        self.state.move_cursor(dy * columns + dx, extend);
        self.pending_scroll = true;
        cx.notify();
    }

    /// Moves the cursor by one screenful.
    fn page_cursor(&mut self, forward: bool, extend: bool, cx: &mut Context<Self>) {
        let step = isize::try_from(self.page_lines * self.grid_columns).unwrap_or(1);
        self.state.move_cursor(if forward { step } else { -step }, extend);
        self.pending_scroll = true;
        cx.notify();
    }

    /// Jumps to the first or last row.
    fn jump_cursor(&mut self, last: bool, extend: bool, cx: &mut Context<Self>) {
        let len = self.state.rows().len();
        if len == 0 {
            return;
        }
        let target = if last { len - 1 } else { 0 };
        if extend {
            self.state.select_range(target);
        } else {
            self.state.select_only(target);
        }
        self.pending_scroll = true;
        cx.notify();
    }

    /// Brings the cursor's line into view when it moved outside the visible
    /// range. `scroll_to_item` is non-strict, so an already-visible line is left
    /// alone; the strategy only decides which edge it lands on when it is not.
    fn scroll_cursor_into_view(&mut self, layout: &Layout) {
        let Some(cursor) = self.state.cursor else {
            return;
        };
        let Some(line) = layout.line_of_row(cursor) else {
            return;
        };
        let strategy = match self.last_cursor {
            Some(previous) if cursor < previous => ScrollStrategy::Top,
            _ => ScrollStrategy::Bottom,
        };
        self.scroll.scroll_to_item(line, strategy);
        self.last_cursor = Some(cursor);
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
            Some(_) => self.buffer.clear(),
            None if !self.state.search_mode => self.buffer.clear(),
            None => {}
        }
        self.buffer_selected = false;
        self.active_smart = None;
        self.active_color = None;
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
            self.pending_scroll = true;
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
                    let original = path.clone();
                    Self::run_op(
                        "Rename",
                        move || ops::rename(&path, &text),
                        move |this, new_path, cx| {
                            this.record_undo(undo::UndoAction::Rename {
                                from: original.clone(),
                                to: new_path.clone(),
                            });
                            this.relocate_tags(&original, &new_path, cx);
                            this.pending_select = Some(new_path);
                        },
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
        self.state.clear_search();
        self.state.clear_selection();
        self.active_smart = None;
        self.active_color = None;
        cx.notify();
    }

    fn cancel_search(&mut self) {
        if let Some(active) = self.search.take() {
            active.handle.cancel();
        }
        self.state.search_running = false;
    }

    fn run_search(&mut self, cx: &mut Context<Self>) {
        self.active_smart = None;
        self.active_color = None;
        let query = Query::parse(&self.buffer);
        if query.is_empty() {
            self.cancel_search();
            self.state.clear_search();
            self.state.clear_selection();
            self.state.search_truncated = false;
            return;
        }
        let Location::Folder(root) = self.state.location.clone() else {
            self.report(UserError::new(
                "Search needs a folder",
                "Open a drive or folder first, then search inside it.",
                Severity::Info,
            ));
            return;
        };
        self.start_search_at(root, query, cx);
    }

    /// Starts a recursive search from `root` with an already parsed query. Used
    /// by the search box and by smart folders.
    fn start_search_at(&mut self, root: PathBuf, query: Query, cx: &mut Context<Self>) {
        self.cancel_search();
        self.state.clear_search();
        self.state.clear_selection();
        self.state.search_truncated = false;
        if query.is_empty() {
            return;
        }
        self.state.search_mode = true;
        self.search_seq += 1;
        let id = self.search_seq;
        let handle = vexlore_search::start(SearchRequest {
            root,
            query,
            include_hidden: self.state.show_hidden,
            tags: Arc::clone(&self.tags),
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
        self.confirm_delete = Some(paths);
        cx.notify();
    }

    fn cancel_delete(&mut self, cx: &mut Context<Self>) {
        if self.confirm_delete.take().is_some() {
            cx.notify();
        }
    }

    fn apply_delete(&mut self, cx: &mut Context<Self>) {
        let Some(paths) = self.confirm_delete.take() else {
            return;
        };
        let count = paths.len();
        Self::run_op(
            "Delete",
            move || vexlore_fs::trash_paths(&paths),
            move |this, items, _| {
                if !items.is_empty() {
                    this.record_undo(undo::UndoAction::Delete { items });
                }
                this.status = Some(format!("Deleted {count} item(s)"));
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
                let mut outcome =
                    PasteOutcome { moved: Vec::new(), copied: Vec::new(), verify: Vec::new() };
                for path in &paths {
                    if cut {
                        let target = ops::move_into(path, &dest)?;
                        outcome.moved.push((path.clone(), target));
                    } else {
                        let target = ops::copy_into(path, &dest)?;
                        if path.is_file() {
                            outcome.verify.push(dialogs::CopyPair {
                                source: path.clone(),
                                dest: target.clone(),
                            });
                        }
                        outcome.copied.push((path.clone(), target));
                    }
                }
                Ok(outcome)
            },
            move |this, outcome, cx| {
                if cut {
                    this.clipboard = None;
                    if !outcome.moved.is_empty() {
                        for (from, to) in &outcome.moved {
                            this.relocate_tags(from, to, cx);
                        }
                        this.record_undo(undo::UndoAction::Move { pairs: outcome.moved.clone() });
                    }
                    this.status = Some(format!("Pasted {} item(s)", outcome.moved.len()));
                } else {
                    let mut created = Vec::with_capacity(outcome.copied.len());
                    for (from, to) in &outcome.copied {
                        this.duplicate_tags(from, to, cx);
                        created.push(to.clone());
                    }
                    if !created.is_empty() {
                        this.record_undo(undo::UndoAction::Copy { created });
                    }
                    if !outcome.verify.is_empty() {
                        this.last_copy = Some(outcome.verify);
                    }
                    this.status = Some(format!("Pasted {} item(s)", outcome.copied.len()));
                }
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
        let typed = typed_text(key, keystroke.key_char.as_deref(), ctrl || mods.platform);

        if self.input.is_some() {
            self.on_key_in_input(key, ctrl || mods.platform, typed, cx);
            return;
        }

        if self.settings_open {
            if key == "escape" || (ctrl && matches!(key, "," | "comma")) {
                self.close_settings(cx);
            }
            return;
        }

        if self.tag_dialog.is_some() {
            self.tag_dialog_key(key, ctrl || mods.platform, typed, cx);
            return;
        }

        if self.smart_dialog.is_some() {
            self.smart_dialog_key(key, ctrl || mods.platform, typed, cx);
            return;
        }

        if self.confirm_delete.is_some() {
            match key {
                "escape" => self.cancel_delete(cx),
                "enter" => self.apply_delete(cx),
                _ => {}
            }
            return;
        }

        if self.quick_search.is_some() && self.quick_key(key, ctrl, alt, typed, cx) {
            cx.notify();
            return;
        }

        if self.context_menu.is_some() && key == "escape" {
            self.close_context_menu(cx);
            return;
        }

        if self.checksum.is_some() && key == "escape" {
            self.close_checksum_dialog(cx);
            return;
        }

        if self.verify.is_some() && key == "escape" {
            self.close_verify_dialog(cx);
            return;
        }

        if self.terminal_focused && self.terminal.is_some() {
            if ctrl && key == "`" {
                self.toggle_terminal(cx);
                return;
            }
            if key == "f6" {
                self.terminal_focused = false;
                self.status = Some("Focus moved to the file list".to_owned());
                cx.notify();
                return;
            }
            if self.send_terminal_key(event, cx) {
                return;
            }
        }

        if key == "escape" && self.open_menu.is_some() {
            self.close_menu(cx);
            return;
        }

        let handled = match (key, ctrl, shift, alt) {
            ("left", false, extend, false) => {
                self.move_cursor_by(-1, 0, extend, cx);
                true
            }
            ("right", false, extend, false) => {
                self.move_cursor_by(1, 0, extend, cx);
                true
            }
            ("up", false, extend, false) => {
                self.move_cursor_by(0, -1, extend, cx);
                true
            }
            ("down", false, extend, false) => {
                self.move_cursor_by(0, 1, extend, cx);
                true
            }
            ("pageup", false, extend, false) => {
                self.page_cursor(false, extend, cx);
                true
            }
            ("pagedown", false, extend, false) => {
                self.page_cursor(true, extend, cx);
                true
            }
            ("home", false, extend, false) => {
                self.jump_cursor(false, extend, cx);
                true
            }
            ("end", false, extend, false) => {
                self.jump_cursor(true, extend, cx);
                true
            }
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
            ("z", true, false, false) => {
                self.undo(cx);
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
            ("," | "comma", true, false, false) => {
                self.open_settings(cx);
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
            (digit @ ("1" | "2" | "3" | "4" | "5" | "6"), true, true, false) => {
                let index = digit.parse::<usize>().map_or(0, |n| n - 1);
                self.set_view(ViewMode::ALL[index], cx);
                true
            }
            ("space", true, false, false) => {
                self.open_quick_search(cx);
                true
            }
            ("`" | "backtick", true, _, _) => {
                self.toggle_terminal(cx);
                true
            }
            _ => false,
        };

        if !handled
            && !ctrl
            && !alt
            && !mods.platform
            && let Some(text) = typed
        {
            self.begin_search_input(cx);
            self.buffer.push_str(text);
            self.on_buffer_changed(cx);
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
        if self.applied_glass != Some(self.glass) {
            if self.glass {
                window.set_background_appearance(WindowBackgroundAppearance::Transparent);
                if let Err(err) = window_vibrancy::apply_acrylic(&*window, None) {
                    tracing::warn!(error = %err, "system acrylic unavailable; using legacy blur");
                    window.set_background_appearance(WindowBackgroundAppearance::Blurred);
                }
            } else {
                let _ = window_vibrancy::clear_acrylic(&*window);
                window.set_background_appearance(WindowBackgroundAppearance::Opaque);
            }
            self.applied_glass = Some(self.glass);
            window.refresh();
        }
        self.watch_bounds(window, cx);
        let window: &Window = window;
        let viewport = window.viewport_size();
        self.viewport_w = f32::from(viewport.width);
        self.viewport_h = f32::from(viewport.height);
        if self.layout_anim == 0 {
            self.auto_sidebar = self.viewport_w < SIDEBAR_AUTO_COLLAPSE;
            self.search_w = search_width_for(self.viewport_w);
            self.sidebar_width = self.sidebar_target(self.viewport_w);
        }
        self.watch_hotkey(window, cx);
        if self.terminal.is_some() {
            self.poll_terminal();
        }
        let available = f32::from(viewport.width) - self.sidebar_width - 24.;
        let columns = self.view.columns_for(available);
        self.grid_columns = columns;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            self.page_lines =
                ((f32::from(viewport.height) - 160.) / self.view.line_height()).max(1.) as usize;
        }
        let rows = self.state.rows();
        let layout = self.ensure_layout(columns);
        if self.pending_scroll {
            self.pending_scroll = false;
            self.scroll_cursor_into_view(&layout);
        }
        let terminal =
            if self.terminal.is_some() { Some(self.render_terminal(p, cx)) } else { None };

        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                this.on_key(event, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _window, cx| this.close_overlays(cx)),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                this.drag_resize(event, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _window, cx| this.end_resize(cx)),
            )
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .p(px(8.))
            .bg(linear_gradient(
                135.,
                linear_color_stop(rgba(p.glow_a), 0.),
                linear_color_stop(rgba(p.glow_b), 1.),
            ))
            .text_color(rgba(p.text))
            .text_sm()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .rounded_xl()
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgba(p.border))
                    .shadow_lg()
                    .child(self.render_toolbar(p, cx))
                    .child(self.render_command_bar(p, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_2()
                    .child(self.render_sidebar(p, cx))
                    .child(self.render_main(p, rows, layout, cx)),
            )
            .children(terminal)
            .child(self.render_status(p))
            .children(self.render_menu(p, cx))
            .children(self.render_confirm(p, cx))
            .children(self.render_context_menu(p, window, cx))
            .children(self.render_checksum_dialog(p, cx))
            .children(self.render_verify_dialog(p, cx))
            .children(self.render_quick_search(p, window, cx))
            .children(self.render_settings(p, cx))
            .children(self.render_tag_dialog(p, cx))
            .children(self.render_smart_dialog(p, cx))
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

/// The expanded sidebar grows with the window but stays comfortable on small
/// screens; 19% of the width, clamped to a readable range.
fn expanded_sidebar_width(viewport: f32) -> f32 {
    (viewport * 0.19).clamp(SIDEBAR_EXPANDED_MIN, SIDEBAR_EXPANDED_MAX)
}

/// The search box takes roughly a quarter of the window, within readable bounds.
fn search_width_for(viewport: f32) -> f32 {
    (viewport * 0.26).clamp(SEARCH_MIN, SEARCH_MAX)
}

/// Which Details columns fit at the current width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnVisibility {
    pub modified: bool,
    pub kind: bool,
    pub size: bool,
}

/// Fits the Details columns into the file area. The name column absorbs the
/// slack first, then less important columns drop out on narrow windows.
fn fit_columns(stored: ColumnWidths, available: f32) -> (ColumnWidths, ColumnVisibility) {
    let mut columns = stored;
    if available < 470. {
        columns.name = (available - 12.).max(160.);
        (columns, ColumnVisibility { modified: false, kind: false, size: false })
    } else if available < 720. {
        columns.name = (available - stored.modified - 12.).clamp(160., stored.name);
        (columns, ColumnVisibility { modified: true, kind: false, size: false })
    } else {
        let others = stored.modified + stored.kind + stored.size + 12.;
        columns.name = (available - others).clamp(180., stored.name);
        (columns, ColumnVisibility { modified: true, kind: true, size: true })
    }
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

#[cfg(test)]
mod tests {
    use super::{ColumnWidths, expanded_sidebar_width, fit_columns, search_width_for, typed_text};

    #[test]
    fn space_types_even_without_a_key_char() {
        assert_eq!(typed_text("space", None, false), Some(" "));
        assert_eq!(typed_text("space", Some(" "), false), Some(" "));
    }

    #[test]
    fn command_keys_do_not_type() {
        assert_eq!(typed_text("space", None, true), None);
    }

    #[test]
    fn control_characters_are_ignored() {
        assert_eq!(typed_text("a", Some("\u{1}"), false), None);
        assert_eq!(typed_text("a", Some("a"), false), Some("a"));
    }

    #[test]
    fn search_and_sidebar_grow_with_the_window() {
        assert!(search_width_for(1920.) > search_width_for(1200.));
        assert!(search_width_for(1200.) > search_width_for(800.));
        assert_eq!(search_width_for(400.), 190.);
        assert_eq!(search_width_for(4000.), 380.);
        assert!(expanded_sidebar_width(1920.) > expanded_sidebar_width(1200.));
        assert_eq!(expanded_sidebar_width(400.), 196.);
        assert_eq!(expanded_sidebar_width(4000.), 260.);
    }

    #[test]
    fn detail_columns_adapt_to_the_available_width() {
        let stored = ColumnWidths { name: 420., modified: 180., kind: 130., size: 96. };
        let (wide, visible) = fit_columns(stored, 900.);
        assert!(visible.modified && visible.kind && visible.size);
        assert_eq!(wide.name, 420.);

        let (middle, visible) = fit_columns(stored, 600.);
        assert!(visible.modified && !visible.kind && !visible.size);
        assert!((160. ..=420.).contains(&middle.name));

        let (narrow, visible) = fit_columns(stored, 400.);
        assert!(!visible.modified && !visible.kind && !visible.size);
        assert_eq!(narrow.name, 388.);
    }
}
