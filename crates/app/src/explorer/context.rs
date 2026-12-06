//! The right-click context menu.
//!
//! The menu is drawn in-app so it follows the Vexlore palette, but every
//! action maps to a real Windows shell verb or a filesystem operation. Items
//! are context-sensitive: file-only actions are dimmed for folders and
//! selection-only actions disappear on the background menu.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{AnyElement, Context, MouseButton, Window, div, px, rgba};
use vexlore_core::error::describe_io_error;
use vexlore_core::{Entry, Severity, UserError};
use vexlore_fs::ops;

use super::{Explorer, Input};
use crate::state::Location;
use crate::theme::Palette;
use crate::ui::context_menu_item;

const PANEL_W: f32 = 246.;
const ITEM_H: f32 = 28.;
const SUBMENU_W: f32 = 208.;

/// What the menu acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Selection,
    Background,
}

/// The open submenu, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Submenu {
    SendTo,
}

#[derive(Debug, Clone)]
pub(super) struct ContextMenu {
    pub x: f32,
    pub y: f32,
    pub target: Target,
    pub submenu: Option<Submenu>,
    /// Whether the single selected folder is already pinned.
    pub pinned: bool,
}

/// A context-menu command. Using one enum keeps every row's closure tiny and
/// lets the renderer stay declarative.
#[derive(Debug, Clone)]
pub(super) enum Action {
    Open,
    OpenWith,
    Cut,
    Copy,
    Paste,
    Rename,
    Delete,
    Tags,
    SendToDesktop,
    SendToDocuments,
    Compress,
    Checksums,
    VerifyCopy,
    TogglePin,
    Share,
    Properties,
    CopyPath,
    NewFolder,
    Refresh,
    SelectAll,
    ToggleTerminal,
    ExternalTerminal,
    ToggleSendTo,
    Undo,
}

impl Explorer {
    /// Opens the menu at a window position. `index` is `None` for a click on
    /// empty space. Right-clicking an unselected row selects it first, exactly
    /// like Explorer does.
    pub(super) fn open_context_menu(
        &mut self,
        index: Option<usize>,
        x: f32,
        y: f32,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = index
            && !self.state.selected.contains(&index)
        {
            self.state.select_only(index);
            self.last_cursor = Some(index);
        }
        if matches!(self.input, Some(Input::Rename(_))) {
            self.commit_input(cx);
        } else if self.input.is_some() {
            self.close_input();
        }
        self.open_menu = None;
        let pinned = self
            .state
            .single_selected()
            .is_some_and(|entry| entry.is_dir() && self.pinned.iter().any(|p| p == &entry.path));
        self.context_menu = Some(ContextMenu {
            x,
            y,
            target: if index.is_some() { Target::Selection } else { Target::Background },
            submenu: None,
            pinned,
        });
        cx.notify();
    }

    pub(super) fn close_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            cx.notify();
        }
    }

    /// Closes the file-list dropdown too; used by click-outside handlers.
    pub(super) fn close_overlays(&mut self, cx: &mut Context<Self>) {
        let had_menu = self.open_menu.take().is_some();
        let had_context = self.context_menu.take().is_some();
        if had_menu || had_context {
            cx.notify();
        }
    }

    fn apply_context(&mut self, action: &Action, cx: &mut Context<Self>) {
        // Send to only opens a submenu, so keep the menu open for it.
        if matches!(action, Action::ToggleSendTo) {
            if let Some(menu) = &mut self.context_menu {
                menu.submenu = if menu.submenu == Some(Submenu::SendTo) {
                    None
                } else {
                    Some(Submenu::SendTo)
                };
                cx.notify();
            }
            return;
        }
        self.context_menu = None;
        match action {
            Action::Open => self.open_selection(cx),
            Action::OpenWith => self.with_first_selected(|path| {
                vexlore_fs::shell::open_with(path)
                    .map_err(|err| describe_io_error(&err, "Opening with"))
            }),
            Action::Cut => {
                self.copy_selected(true);
                cx.notify();
            }
            Action::Copy => {
                self.copy_selected(false);
                cx.notify();
            }
            Action::Paste => self.paste(cx),
            Action::Rename => self.rename_selected(cx),
            Action::Delete => self.delete_selected(cx),
            Action::Tags => self.open_tag_dialog(cx),
            Action::SendToDesktop => self.send_to(dirs::desktop_dir(), cx),
            Action::SendToDocuments => self.send_to(dirs::document_dir(), cx),
            Action::Compress => self.compress_selection(cx),
            Action::Checksums => self.open_checksum_dialog(cx),
            Action::VerifyCopy => self.open_verify_dialog(cx),
            Action::TogglePin => self.toggle_pin(cx),
            Action::Share => self.with_first_selected(|path| {
                vexlore_fs::shell::invoke_verb(path, "Share")
                    .map_err(|err| describe_io_error(&err, "Sharing"))
            }),
            Action::Properties => self.with_first_selected(|path| {
                vexlore_fs::shell::invoke_verb(path, "Properties")
                    .map_err(|err| describe_io_error(&err, "Opening properties"))
            }),
            Action::CopyPath => self.copy_path(cx),
            Action::NewFolder => self.new_folder(cx),
            Action::Refresh => self.refresh(cx),
            Action::SelectAll => {
                self.state.select_all();
                cx.notify();
            }
            Action::ToggleTerminal => self.toggle_terminal(cx),
            Action::ExternalTerminal => self.open_terminal_here(),
            Action::ToggleSendTo => {}
            Action::Undo => self.undo(cx),
        }
        cx.notify();
    }

    fn open_selection(&mut self, cx: &mut Context<Self>) {
        let entries = self.state.selected_entries();
        if entries.is_empty() {
            return;
        }
        if entries.len() == 1 {
            if let Some(index) = self.state.selected.iter().next().copied() {
                self.activate(index, cx);
            }
            return;
        }
        let mut opened = 0_usize;
        let mut failed = 0_usize;
        for entry in entries.iter().filter(|entry| !entry.is_dir()) {
            match vexlore_fs::shell::open_path(&entry.path) {
                Ok(()) => opened += 1,
                Err(_) => failed += 1,
            }
        }
        self.status = Some(match failed {
            0 => format!("Opened {opened} item(s)"),
            _ => format!("Opened {opened} item(s); {failed} could not be opened"),
        });
        cx.notify();
    }

    fn with_first_selected(
        &mut self,
        action: impl FnOnce(&std::path::Path) -> Result<(), UserError>,
    ) {
        let Some(entry) = self.state.selected_entries().into_iter().next() else {
            return;
        };
        match action(&entry.path) {
            Ok(()) => self.status = Some(format!("{}: {}", entry.name, "done")),
            Err(err) => self.report(err),
        }
    }

    fn send_to(&mut self, target: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(target) = target.filter(|path| path.is_dir()) else {
            self.report(UserError::new(
                "Send to is unavailable",
                "The destination folder could not be found.",
                Severity::Info,
            ));
            return;
        };
        let paths = self.selected_paths();
        if paths.is_empty() {
            return;
        }
        let label = target.file_name().map_or_else(
            || target.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        Self::run_op(
            "Send to",
            move || {
                let mut created = Vec::new();
                for path in &paths {
                    let target = ops::copy_into(path, &target)?;
                    created.push((path.clone(), target));
                }
                Ok(created)
            },
            move |this, created, cx| {
                if created.is_empty() {
                    return;
                }
                let mut new_paths = Vec::with_capacity(created.len());
                for (source, target) in &created {
                    this.duplicate_tags(source, target, cx);
                    new_paths.push(target.clone());
                }
                this.record_undo(super::undo::UndoAction::Copy { created: new_paths });
                this.status = Some(format!("Sent {} item(s) to {label}", created.len()));
            },
            cx,
        );
    }

    fn compress_selection(&mut self, cx: &mut Context<Self>) {
        let Location::Folder(dir) = self.state.location.clone() else {
            self.report(UserError::new(
                "Compress needs a folder",
                "Open a drive or folder before compressing items.",
                Severity::Info,
            ));
            return;
        };
        let items = self.selected_paths();
        if items.is_empty() {
            return;
        }
        Self::run_op(
            "Compress",
            move || vexlore_fs::compress_to_zip(&items, &dir),
            |this, path, _| {
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                this.status = Some(format!("Created {name}"));
            },
            cx,
        );
    }

    fn toggle_pin(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.state.single_selected() else {
            return;
        };
        if !entry.is_dir() {
            return;
        }
        if let Some(index) = self.pinned.iter().position(|path| path == &entry.path) {
            self.pinned.remove(index);
            self.status = Some(format!("Unpinned {}", entry.name));
        } else {
            self.pinned.push(entry.path);
            self.status = Some(format!("Pinned {} to the sidebar", entry.name));
        }
        self.persist_settings(cx);
        cx.notify();
    }

    /// Renders the context menu and its optional submenu.
    pub(super) fn render_context_menu(
        &self,
        p: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.context_menu.as_ref()?;
        let items = self.context_items(p, menu, cx);
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);

        let rows = match menu.target {
            Target::Selection => 19.,
            Target::Background => 12.,
        };
        let height = rows * ITEM_H + 16.;
        let x = menu.x.clamp(8., (width - PANEL_W - 8.).max(8.));
        // `viewport_size` can include window chrome on Windows, so keep a
        // generous bottom margin; a menu that runs off-screen is worse than one
        // that opens a little higher than the pointer.
        let y = menu.y.min((f32::from(viewport.height) - height - 178.).max(8.));

        let mut panel = div()
            .id("context-menu")
            .absolute()
            .top(px(y))
            .left(px(x))
            .w(px(PANEL_W))
            .p_1()
            .flex()
            .flex_col()
            .rounded_lg()
            .bg(rgba(p.popup))
            .border_1()
            .border_color(rgba(p.border))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .children(items);

        if let Some(submenu) = menu.submenu {
            // Flip the submenu to the left when the panel sits near the right edge.
            let offset =
                if x + PANEL_W + SUBMENU_W + 8. > width { -(SUBMENU_W + 2.) } else { PANEL_W + 2. };
            panel = panel.child(Self::render_submenu(p, submenu, offset, ITEM_H * 8.5, cx));
        }
        Some(panel.into_any_element())
    }

    fn render_submenu(
        p: Palette,
        submenu: Submenu,
        offset: f32,
        top: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let heading = match submenu {
            Submenu::SendTo => "Send to",
        };
        let rows = match submenu {
            Submenu::SendTo => vec![
                Self::action_item(
                    p,
                    "ctx-send-desktop",
                    "desktop",
                    "Desktop",
                    None,
                    true,
                    false,
                    Action::SendToDesktop,
                    cx,
                ),
                Self::action_item(
                    p,
                    "ctx-send-docs",
                    "file-text",
                    "Documents",
                    None,
                    true,
                    false,
                    Action::SendToDocuments,
                    cx,
                ),
            ],
        };
        div()
            .id("context-submenu")
            .absolute()
            .top(px(top))
            .left(px(offset))
            .w(px(SUBMENU_W))
            .p_1()
            .flex()
            .flex_col()
            .rounded_lg()
            .bg(rgba(p.popup))
            .border_1()
            .border_color(rgba(p.border))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(rgba(p.text_dim))
                    .child(heading.to_owned()),
            )
            .children(rows)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn action_item(
        p: Palette,
        id: &'static str,
        icon_name: &str,
        label: &str,
        shortcut: Option<&str>,
        enabled: bool,
        danger: bool,
        action: Action,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        context_menu_item(
            p,
            id,
            icon_name,
            label,
            shortcut,
            enabled,
            danger,
            cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                this.apply_context(&action, cx);
            }),
        )
        .into_any_element()
    }

    fn context_items(
        &self,
        p: Palette,
        menu: &ContextMenu,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let single = self.state.single_selected();
        let one_file = single.as_ref().is_some_and(|entry| !entry.is_dir());
        let one_dir = single.as_ref().is_some_and(Entry::is_dir);
        let has_selection = !self.state.selected.is_empty();
        let in_folder = matches!(self.state.location, Location::Folder(_));

        let mut items = Vec::new();
        match menu.target {
            Target::Selection => {
                items.push(Self::action_item(
                    p,
                    "ctx-open",
                    "external-link",
                    "Open",
                    Some("Enter"),
                    has_selection,
                    false,
                    Action::Open,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-open-with",
                    "external-link",
                    "Open with…",
                    None,
                    one_file,
                    false,
                    Action::OpenWith,
                    cx,
                ));
                items.push(separator(p));
                items.push(Self::action_item(
                    p,
                    "ctx-cut",
                    "scissors",
                    "Cut",
                    Some("Ctrl+X"),
                    has_selection,
                    false,
                    Action::Cut,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-copy",
                    "copy",
                    "Copy",
                    Some("Ctrl+C"),
                    has_selection,
                    false,
                    Action::Copy,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-paste",
                    "clipboard",
                    "Paste",
                    Some("Ctrl+V"),
                    in_folder && self.clipboard.is_some(),
                    false,
                    Action::Paste,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-rename",
                    "pencil",
                    "Rename",
                    Some("F2"),
                    single.is_some(),
                    false,
                    Action::Rename,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-delete",
                    "trash",
                    "Delete",
                    Some("Del"),
                    has_selection,
                    true,
                    Action::Delete,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-tags",
                    "tag",
                    "Tags and colour label",
                    None,
                    has_selection,
                    false,
                    Action::Tags,
                    cx,
                ));
                items.push(separator(p));
                items.push(Self::action_item(
                    p,
                    "ctx-send-to",
                    "send",
                    "Send to",
                    Some("›"),
                    has_selection,
                    false,
                    Action::ToggleSendTo,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-compress",
                    "archive",
                    "Compress to ZIP",
                    None,
                    has_selection,
                    false,
                    Action::Compress,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-checksum",
                    "hash",
                    "Checksums…",
                    None,
                    one_file,
                    false,
                    Action::Checksums,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-verify",
                    "badge-check",
                    "Verify last copy",
                    None,
                    self.last_copy.is_some(),
                    false,
                    Action::VerifyCopy,
                    cx,
                ));
                items.push(separator(p));
                items.push(Self::action_item(
                    p,
                    "ctx-pin",
                    "pin",
                    if menu.pinned { "Unpin from sidebar" } else { "Pin to sidebar" },
                    None,
                    one_dir,
                    false,
                    Action::TogglePin,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-share",
                    "share",
                    "Share",
                    None,
                    single.is_some(),
                    false,
                    Action::Share,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-properties",
                    "info",
                    "Properties",
                    Some("Alt+Enter"),
                    single.is_some(),
                    false,
                    Action::Properties,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-copy-path",
                    "link",
                    "Copy path",
                    Some("Ctrl+Shift+C"),
                    has_selection,
                    false,
                    Action::CopyPath,
                    cx,
                ));
            }
            Target::Background => {
                items.push(Self::action_item(
                    p,
                    "ctx-undo",
                    "refresh-cw",
                    "Undo",
                    Some("Ctrl+Z"),
                    self.can_undo(),
                    false,
                    Action::Undo,
                    cx,
                ));
                items.push(separator(p));
                items.push(Self::action_item(
                    p,
                    "ctx-new",
                    "folder-plus",
                    "New folder",
                    Some("Ctrl+Shift+N"),
                    in_folder,
                    false,
                    Action::NewFolder,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-bg-paste",
                    "clipboard",
                    "Paste",
                    Some("Ctrl+V"),
                    in_folder && self.clipboard.is_some(),
                    false,
                    Action::Paste,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-refresh",
                    "refresh-cw",
                    "Refresh",
                    Some("F5"),
                    true,
                    false,
                    Action::Refresh,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-select-all",
                    "check",
                    "Select all",
                    Some("Ctrl+A"),
                    true,
                    false,
                    Action::SelectAll,
                    cx,
                ));
                items.push(separator(p));
                items.push(Self::action_item(
                    p,
                    "ctx-terminal",
                    "terminal",
                    "Terminal pane",
                    Some("Ctrl+`"),
                    true,
                    false,
                    Action::ToggleTerminal,
                    cx,
                ));
                items.push(Self::action_item(
                    p,
                    "ctx-terminal-external",
                    "external-link",
                    "Open Windows Terminal",
                    None,
                    in_folder,
                    false,
                    Action::ExternalTerminal,
                    cx,
                ));
                items.push(separator(p));
                items.push(Self::action_item(
                    p,
                    "ctx-bg-verify",
                    "badge-check",
                    "Verify last copy",
                    None,
                    self.last_copy.is_some(),
                    false,
                    Action::VerifyCopy,
                    cx,
                ));
            }
        }
        items
    }
}

fn separator(p: Palette) -> AnyElement {
    div().h(px(1.)).my_0p5().mx_2().bg(rgba(p.border)).into_any_element()
}
