//! Window chrome around the file area: the two toolbars and dropdown menus,
//! the sidebar, the message banner, the details header and the status bar.

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, MouseButton, Stateful, Window, div,
    linear_color_stop, linear_gradient, px, rgb, rgba,
};
use vexlore_core::error::{Severity, UserError};
use vexlore_core::format::human_size;
use vexlore_core::{ColorLabel, Entry, GroupBy, SortKey};
use vexlore_fs::DriveSpace;

use super::content::Layout;
use super::{Column, Explorer, Input, Menu, MenuAction};
use crate::settings::{SmartFolder, ThemeMode, ViewMode};
use crate::state::Location;
use crate::theme::Palette;
use crate::ui::{
    command_button, dropdown_button, icon, icon_button, menu_item, section_label, vertical_divider,
};

const TOOLBAR_H: f32 = 52.;
const COMMAND_BAR_H: f32 = 42.;
const DROPDOWN_W: f32 = 40.;
const DROPDOWN_GAP: f32 = 4.;
const MENU_PANEL_W: f32 = 200.;
const SIDEBAR_NARROW: f32 = 96.;
const GROUPS: [GroupBy; 4] = [GroupBy::None, GroupBy::Type, GroupBy::Modified, GroupBy::Size];
const SORT_KEYS: [SortKey; 4] = [SortKey::Name, SortKey::Modified, SortKey::Type, SortKey::Size];

impl Explorer {
    pub(super) fn render_toolbar(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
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
            .h(px(TOOLBAR_H))
            .px_3()
            .bg(rgba(p.surface))
            .border_b_1()
            .border_color(rgba(p.border))
            .child(icon_button(
                p,
                "toggle-sidebar",
                "panel-left",
                "Toggle sidebar (Ctrl+B)",
                true,
                cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_sidebar(cx)),
            ))
            .child(icon_button(
                p,
                "theme-toggle",
                theme_icon,
                &format!("{} · click to change", theme_name(self.theme_mode)),
                true,
                cx.listener(|this, _: &ClickEvent, _, cx| this.cycle_theme(cx)),
            ))
            .child(div().w(px(6.)))
            .child(icon_button(
                p,
                "nav-back",
                "arrow-left",
                "Back (Alt+Left)",
                self.state.can_go_back(),
                cx.listener(|this, _: &ClickEvent, _, cx| this.go_back(cx)),
            ))
            .child(icon_button(
                p,
                "nav-forward",
                "arrow-right",
                "Forward (Alt+Right)",
                self.state.can_go_forward(),
                cx.listener(|this, _: &ClickEvent, _, cx| this.go_forward(cx)),
            ))
            .child(icon_button(
                p,
                "nav-up",
                "arrow-up",
                "Up one folder (Backspace)",
                can_go_up,
                cx.listener(|this, _: &ClickEvent, _, cx| this.go_up(cx)),
            ))
            .child(icon_button(
                p,
                "nav-refresh",
                "refresh-cw",
                "Refresh (F5)",
                true,
                cx.listener(|this, _: &ClickEvent, _, cx| this.refresh(cx)),
            ))
            .child(div().w(px(8.)))
            .child(self.render_address(p, cx))
            .child(self.render_search_box(p, cx))
    }

    /// Second toolbar row: file commands on the left, Sort / Group / View on the right.
    pub(super) fn render_command_bar(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let has_selection = !self.state.selected.is_empty();
        let single = self.state.selected.len() == 1;
        let single_file = self.state.single_selected().is_some_and(|entry| !entry.is_dir());
        let in_folder = matches!(self.state.location, Location::Folder(_));
        let can_paste = in_folder && self.clipboard.is_some();

        div()
            .flex()
            .items_center()
            .gap_1()
            .h(px(COMMAND_BAR_H))
            .px_3()
            .bg(rgba(p.surface))
            .child(command_button(
                p,
                "cmd-new",
                "folder-plus",
                "New folder (Ctrl+Shift+N)",
                in_folder,
                cx.listener(|this, _: &ClickEvent, _, cx| this.new_folder(cx)),
            ))
            .child(vertical_divider(p))
            .child(command_button(
                p,
                "cmd-cut",
                "scissors",
                "Cut (Ctrl+X)",
                has_selection,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.copy_selected(true);
                    cx.notify();
                }),
            ))
            .child(command_button(
                p,
                "cmd-copy",
                "copy",
                "Copy (Ctrl+C)",
                has_selection,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.copy_selected(false);
                    cx.notify();
                }),
            ))
            .child(command_button(
                p,
                "cmd-paste",
                "clipboard",
                "Paste (Ctrl+V)",
                can_paste,
                cx.listener(|this, _: &ClickEvent, _, cx| this.paste(cx)),
            ))
            .child(command_button(
                p,
                "cmd-rename",
                "pencil",
                "Rename (F2)",
                single,
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    window.focus(&this.focus);
                    this.rename_selected(cx);
                }),
            ))
            .child(command_button(
                p,
                "cmd-delete",
                "trash",
                "Delete to Recycle Bin (Del)",
                has_selection,
                cx.listener(|this, _: &ClickEvent, _, cx| this.delete_selected(cx)),
            ))
            .child(vertical_divider(p))
            .child(command_button(
                p,
                "cmd-copy-path",
                "link",
                "Copy full path (Ctrl+Shift+C)",
                has_selection,
                cx.listener(|this, _: &ClickEvent, _, cx| this.copy_path(cx)),
            ))
            .child(vertical_divider(p))
            .child(command_button(
                p,
                "cmd-checksums",
                "hash",
                "Checksums (SHA-256 and MD5)",
                single_file,
                cx.listener(|this, _: &ClickEvent, _, cx| this.open_checksum_dialog(cx)),
            ))
            .child(command_button(
                p,
                "cmd-terminal",
                "terminal",
                "Terminal pane (Ctrl+`)",
                true,
                cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_terminal(cx)),
            ))
            .child(div().flex_1())
            .child(self.dropdown(p, Menu::Sort, "menu-sort", cx))
            .child(self.dropdown(p, Menu::Group, "menu-group", cx))
            .child(self.dropdown(p, Menu::View, "menu-view", cx))
    }

    fn dropdown(
        &self,
        p: Palette,
        menu: Menu,
        id: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (icon_name, label) = match menu {
            Menu::Sort => {
                ("arrow-up-down", format!("Sort: {}", sort_key_label(self.state.sort.key)))
            }
            Menu::Group => ("layers", format!("Group: {}", self.state.group_by.label())),
            Menu::View => (view_icon(self.view), self.view.label().to_owned()),
        };
        dropdown_button(
            p,
            id,
            icon_name,
            if self.open_menu == Some(menu) { "" } else { &label },
            self.open_menu == Some(menu),
            cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_menu(menu, cx)),
        )
    }

    /// The open dropdown panel, anchored under its button. Its position depends
    /// on the fixed widths of the dropdowns in the command bar.
    pub(super) fn render_menu(&self, p: Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.open_menu?;
        let index = match menu {
            Menu::View => 0.,
            Menu::Group => 1.,
            Menu::Sort => 2.,
        };
        let right = 20. + index * (DROPDOWN_W + DROPDOWN_GAP);
        let entries = self.menu_entries(p, menu, cx);
        Some(
            div()
                .absolute()
                .top(px(TOOLBAR_H + COMMAND_BAR_H + 4.))
                .right(px(right))
                .w(px(MENU_PANEL_W))
                .p_1()
                .flex()
                .flex_col()
                .rounded_lg()
                .bg(rgba(p.popup))
                .border_1()
                .border_color(rgba(p.border))
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(entries)
                .into_any_element(),
        )
    }

    fn menu_entries(&self, p: Palette, menu: Menu, cx: &mut Context<Self>) -> Vec<AnyElement> {
        match menu {
            Menu::Sort => {
                let mut items: Vec<AnyElement> = SORT_KEYS
                    .into_iter()
                    .enumerate()
                    .map(|(i, key)| {
                        Self::choice(
                            p,
                            ("sort-key", i),
                            sort_key_label(key),
                            self.state.sort.key == key,
                            MenuAction::Sort(key),
                            cx,
                        )
                    })
                    .collect();
                items.push(separator(p));
                items.push(Self::choice(
                    p,
                    ("sort-dir", 0),
                    "Ascending",
                    !self.state.sort.descending,
                    MenuAction::Descending(false),
                    cx,
                ));
                items.push(Self::choice(
                    p,
                    ("sort-dir", 1),
                    "Descending",
                    self.state.sort.descending,
                    MenuAction::Descending(true),
                    cx,
                ));
                items
            }
            Menu::Group => GROUPS
                .into_iter()
                .enumerate()
                .map(|(i, group)| {
                    Self::choice(
                        p,
                        ("group", i),
                        group.label(),
                        self.state.group_by == group,
                        MenuAction::Group(group),
                        cx,
                    )
                })
                .collect(),
            Menu::View => ViewMode::ALL
                .into_iter()
                .enumerate()
                .map(|(i, view)| {
                    Self::choice(
                        p,
                        ("view", i),
                        view.label(),
                        self.view == view,
                        MenuAction::View(view),
                        cx,
                    )
                })
                .collect(),
        }
    }

    fn choice(
        p: Palette,
        id: (&'static str, usize),
        label: &str,
        checked: bool,
        action: MenuAction,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        menu_item(
            p,
            id,
            label,
            checked,
            cx.listener(move |this, _: &ClickEvent, _, cx| this.apply_menu(action, cx)),
        )
        .into_any_element()
    }

    fn render_address(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let editing = self.input == Some(Input::Address);
        let bar = div()
            .id("address")
            .flex()
            .flex_1()
            .min_w(px(160.))
            .items_center()
            .gap_1()
            .h(px(34.))
            .px_3()
            .rounded_md()
            .bg(rgba(p.surface_2))
            .border_1()
            .border_color(rgba(if editing { p.accent } else { p.border }))
            .overflow_hidden();

        if editing {
            let text = div()
                .flex_1()
                .min_w_0()
                .whitespace_nowrap()
                .overflow_hidden()
                .px_1()
                .rounded_sm()
                .when(self.buffer_selected, |d| d.bg(rgba(p.selected)))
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
                        .hover(|s| s.bg(rgba(p.hover)))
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

    fn render_search_box(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let editing = self.input == Some(Input::Search);
        // The text buffer is shared with the address bar and rename editor, so
        // only show it here while this box owns it (editing or showing results).
        let shows_query = editing || self.state.search_mode;
        let content = if !shows_query || (self.buffer.is_empty() && !editing) {
            let hint =
                if self.search_w < 270. { "Search" } else { "Search  (ext:rs  size:>1mb  -draft)" };
            div().text_color(rgba(p.text_dim)).child(hint)
        } else {
            div()
                .when(editing && self.buffer_selected, |d| d.bg(rgba(p.selected)).rounded_sm())
                .child(format!("{}{}", self.buffer, if editing { "▏" } else { "" }))
        };
        div()
            .id("search")
            .flex()
            .items_center()
            .gap_2()
            .w(px(self.search_w))
            .min_w(px(160.))
            .flex_none()
            .h(px(34.))
            .px_3()
            .rounded_md()
            .bg(rgba(p.surface_2))
            .border_1()
            .border_color(rgba(if editing { p.accent } else { p.border }))
            .cursor_text()
            .overflow_hidden()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.begin_search_input(cx)))
            .child(icon("search", p.icon, 16.))
            .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().child(content))
            .when(self.state.search_running, |d| d.child(icon("refresh-cw", p.accent, 14.)))
    }

    /// The sidebar width is animated; labels are clipped by the sidebar's own
    /// overflow, so the collapsed state shows only the icons.
    pub(super) fn render_sidebar(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let narrow = self.sidebar_width < SIDEBAR_NARROW;
        let mut sidebar = div()
            .flex()
            .flex_col()
            .w(px(self.sidebar_width))
            .h_full()
            .flex_none()
            .py_2()
            .px_2()
            .rounded_xl()
            .border_1()
            .border_color(rgba(p.border))
            .shadow_sm()
            .bg(rgba(p.sidebar))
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
        if !self.pinned.is_empty() {
            sidebar = sidebar.child(section_or_divider(p, "Pinned", narrow));
            for (index, path) in self.pinned.iter().enumerate() {
                let label = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                sidebar = sidebar.child(self.sidebar_item(
                    p,
                    ("pinned", index),
                    &label,
                    "pin",
                    Location::Folder(path.clone()),
                    cx,
                ));
            }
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
            sidebar = sidebar.child(self.drive_item(p, ("drive", index), drive, cx));
        }
        let used_colors = self.tags.used_colors();
        if !used_colors.is_empty() {
            sidebar = sidebar.child(section_or_divider(p, "Colours", narrow));
            for (color, count) in used_colors {
                sidebar = sidebar.child(self.color_item(p, color, count, narrow, cx));
            }
        }
        sidebar = sidebar.child(section_or_divider(p, "Smart folders", narrow));
        for (index, folder) in self.smart_folders.iter().enumerate() {
            sidebar = sidebar.child(self.smart_item(p, index, folder, narrow, cx));
        }
        sidebar = sidebar.child(self.new_smart_item(p, narrow, cx));
        sidebar = sidebar.child(div().flex_1()).child(self.settings_item(p, cx));
        sidebar
    }

    /// A drive row with the Windows-style thin capacity bar underneath.
    fn drive_item(
        &self,
        p: Palette,
        id: (&'static str, usize),
        drive: &Entry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let target = Location::Folder(drive.path.clone());
        let active = self.state.location == target;
        // The rail hides labels; keep the bar out of it so nothing overflows.
        let expanded = self.sidebar_width > SIDEBAR_NARROW + 8.;
        let letter = drive.path.to_string_lossy().chars().next().map(|c| c.to_ascii_uppercase());
        let space = letter.and_then(|letter| self.drive_space.get(&letter).copied());
        let mut row = div()
            .id(id)
            .flex()
            .flex_col()
            .justify_center()
            .gap_1()
            .h(px(if expanded { 44. } else { 32. }))
            .px_3()
            .rounded_md()
            .cursor_pointer()
            .when(active, |d| d.bg(rgba(p.selected)))
            .hover(|style| style.bg(rgba(p.hover)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.navigate(target.clone(), true, cx);
            }));
        if let Some(space) = space {
            let detail = format!(
                "{} free of {} ({}% used)",
                human_size(space.free),
                human_size(space.total),
                used_percent(space),
            );
            row = row.tooltip(crate::ui::tip(p, &detail));
        }
        let mut label = div()
            .flex()
            .items_center()
            .gap_3()
            .child(icon("hard-drive", if active { p.accent } else { p.icon_drive }, 16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(drive.name.clone()),
            );
        if expanded && let Some(space) = space {
            label = label.child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(rgba(p.text_dim))
                    .child(format!("{}%", used_percent(space))),
            );
        }
        row = row.child(label);
        if expanded && let Some(space) = space {
            row = row.child(usage_bar(p, space, self.sidebar_width));
        }
        row
    }

    fn smart_item(
        &self,
        p: Palette,
        index: usize,
        folder: &SmartFolder,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active = self.is_smart_active(index);
        div()
            .id(("smart", index))
            .flex()
            .items_center()
            .gap_3()
            .h(px(32.))
            .px_3()
            .rounded_md()
            .cursor_pointer()
            .when(active, |d| d.bg(rgba(p.selected)))
            .hover(|style| style.bg(rgba(p.hover)))
            .tooltip(crate::ui::tip(p, &format!("Smart folder: {}", folder.name)))
            .child(icon("search", if active { p.accent } else { p.icon }, 16.))
            .when(!narrow, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_xs()
                        .child(folder.name.clone()),
                )
                .child(
                    div()
                        .id(("smart-del", index))
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(18.))
                        .h(px(18.))
                        .rounded_sm()
                        .cursor_pointer()
                        .hover(|style| style.bg(rgba(p.hover)))
                        .child(icon("x", p.text_dim, 11.))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.delete_smart_folder(index, cx);
                        })),
                )
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.open_smart_folder(index, cx);
            }))
    }

    #[allow(clippy::unused_self)]
    fn new_smart_item(
        &self,
        p: Palette,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id("smart-new")
            .flex()
            .items_center()
            .gap_3()
            .h(px(30.))
            .px_3()
            .rounded_md()
            .cursor_pointer()
            .hover(|style| style.bg(rgba(p.hover)))
            .tooltip(crate::ui::tip(p, "New smart folder"))
            .child(icon("folder-plus", p.text_dim, 15.))
            .when(!narrow, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(rgba(p.text_muted))
                        .whitespace_nowrap()
                        .child("New smart folder"),
                )
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_smart_dialog(cx)))
    }

    fn color_item(
        &self,
        p: Palette,
        color: ColorLabel,
        count: usize,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active = self.is_color_active(color);
        div()
            .id(("colour", color as usize))
            .flex()
            .items_center()
            .gap_3()
            .h(px(30.))
            .px_3()
            .rounded_md()
            .cursor_pointer()
            .when(active, |d| d.bg(rgba(p.selected)))
            .hover(|style| style.bg(rgba(p.hover)))
            .tooltip(crate::ui::tip(p, &format!("Show {} labelled items", color.label())))
            .child(
                div()
                    .w(px(10.))
                    .h(px(10.))
                    .flex_none()
                    .rounded_full()
                    .bg(rgb(color.rgb()))
                    .shadow_sm(),
            )
            .when(!narrow, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_xs()
                        .child(color.label()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(rgba(p.text_dim))
                        .child(count.to_string()),
                )
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.open_color_label(color, cx);
            }))
    }

    fn settings_item(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("settings-open")
            .flex()
            .items_center()
            .gap_3()
            .h(px(34.))
            .px_3()
            .rounded_md()
            .cursor_pointer()
            .when(self.settings_open, |d| d.bg(rgba(p.selected)))
            .hover(|style| style.bg(rgba(p.hover)))
            .tooltip(crate::ui::tip(p, "Settings (Ctrl+,)"))
            .child(icon("settings", if self.settings_open { p.accent } else { p.icon }, 16.))
            .child(div().min_w_0().overflow_hidden().whitespace_nowrap().child("Settings"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_settings(cx)))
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
            .when(active, |d| d.bg(rgba(p.selected)))
            .hover(|s| s.bg(rgba(p.hover)))
            .child(icon(icon_name, if active { p.accent } else { p.icon }, 16.))
            .child(div().min_w_0().overflow_hidden().whitespace_nowrap().child(label.to_owned()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.navigate(target.clone(), true, cx);
            }))
    }

    pub(super) fn render_main(
        &self,
        p: Palette,
        rows: Arc<Vec<Entry>>,
        layout: Arc<Layout>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded_xl()
            .border_1()
            .border_color(rgba(p.border))
            .shadow_sm()
            .bg(rgba(p.surface_2))
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                    window.focus(&this.focus);
                    this.terminal_focused = false;
                    this.open_context_menu(
                        None,
                        f32::from(event.position.x),
                        f32::from(event.position.y),
                        cx,
                    );
                }),
            );
        if let Some(error) = &self.state.error {
            main = main.child(Self::render_banner(p, error, cx));
        }
        if self.view == ViewMode::Details {
            main = main.child(self.render_header(p, cx));
        }
        if layout.is_empty() {
            main.child(self.render_empty(p))
        } else {
            main.child(self.render_file_list(p, rows, layout, cx))
        }
    }

    fn render_banner(
        p: Palette,
        error: &UserError,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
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
            .bg(rgba(p.surface_2))
            .border_1()
            .border_color(rgba(color))
            .child(icon("alert-triangle", color, 18.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(error.title.clone()))
                    .child(div().text_color(rgba(p.text_muted)).child(error.detail.clone())),
            )
            .child(icon_button(
                p,
                "banner-dismiss",
                "x",
                "Dismiss message",
                true,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.state.error = None;
                    cx.notify();
                }),
            ))
    }

    /// Details header. Header and rows use the same fixed widths, so columns always line up.
    fn render_header(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (columns, visible) = self.fitted_columns();
        div()
            .flex()
            .items_center()
            .h(px(32.))
            .px_3()
            .border_b_1()
            .border_color(rgba(p.border))
            .child(self.header_cell(
                p,
                "col-name",
                "Name",
                SortKey::Name,
                Column::Name,
                columns.name,
                cx,
            ))
            .when(visible.modified, |d| {
                d.child(self.header_cell(
                    p,
                    "col-modified",
                    "Modified",
                    SortKey::Modified,
                    Column::Modified,
                    columns.modified,
                    cx,
                ))
            })
            .when(visible.kind, |d| {
                d.child(self.header_cell(
                    p,
                    "col-type",
                    "Type",
                    SortKey::Type,
                    Column::Kind,
                    columns.kind,
                    cx,
                ))
            })
            .when(visible.size, |d| {
                d.child(self.header_cell(
                    p,
                    "col-size",
                    "Size",
                    SortKey::Size,
                    Column::Size,
                    columns.size,
                    cx,
                ))
            })
            .child(div().flex_1())
    }

    #[allow(clippy::too_many_arguments)]
    fn header_cell(
        &self,
        p: Palette,
        id: &'static str,
        label: &'static str,
        key: SortKey,
        column: Column,
        width: f32,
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
            .text_color(rgba(if active { p.text } else { p.text_muted }))
            .hover(|s| s.text_color(rgba(p.text)))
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
            .w(px(6.))
            .cursor(gpui::CursorStyle::ResizeLeftRight)
            .hover(|s| s.bg(rgba(p.accent)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, _| {
                    this.begin_resize(column, f32::from(event.position.x));
                }),
            );
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h_full()
            .w(px(width))
            .pr(px(6.))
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
            .child(div().text_color(rgba(p.text_muted)).child(message))
    }

    /// Modal confirmation for Delete. The backdrop swallows clicks, so the list
    /// underneath cannot change while the dialog is open.
    pub(super) fn render_confirm(&self, p: Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paths = self.confirm_delete.as_ref()?;
        let count = paths.len();
        let (title, detail) = if count == 1 {
            let name = paths[0].file_name().map_or_else(
                || paths[0].display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            (
                format!("Delete “{name}”?"),
                "It will be moved to the Recycle Bin. On drives without a Recycle Bin, it is deleted permanently.",
            )
        } else {
            (
                format!("Delete {count} items?"),
                "They will be moved to the Recycle Bin. On drives without a Recycle Bin, they are deleted permanently.",
            )
        };
        Some(
            div()
                .id("confirm-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x00_00_00_66))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.cancel_delete(cx);
                }))
                .child(
                    div()
                        .id("confirm-panel")
                        .w(px(430.))
                        .p_5()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .rounded_xl()
                        .bg(rgba(p.popup))
                        .border_1()
                        .border_color(rgba(p.border))
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(icon("trash", p.danger, 26.))
                                .child(
                                    div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title),
                                ),
                        )
                        .child(div().text_color(rgba(p.text_muted)).child(detail))
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(dialog_button(
                                    p,
                                    "confirm-cancel",
                                    "Cancel",
                                    false,
                                    cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.cancel_delete(cx);
                                    }),
                                ))
                                .child(dialog_button(
                                    p,
                                    "confirm-delete",
                                    "Delete",
                                    true,
                                    cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.apply_delete(cx);
                                    }),
                                )),
                        ),
                )
                .into_any_element(),
        )
    }

    pub(super) fn render_status(&self, p: Palette) -> impl IntoElement + use<> {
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
            parts.push("showing first 5,000 matches".to_owned());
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
            .h(px(26.))
            .px_2()
            .text_xs()
            .text_color(rgba(p.text_muted))
            .overflow_hidden()
            .whitespace_nowrap()
            .child(parts.join("   ·   "))
    }
}

fn section_or_divider(p: Palette, label: &str, narrow: bool) -> Div {
    if narrow { div().h(px(1.)).mx_2().my_2().bg(rgba(p.border)) } else { section_label(p, label) }
}

fn used_percent(space: DriveSpace) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let percent = (space.used_ratio() * 100.).round() as u32;
    percent.min(100)
}

/// The thin blue bar under each drive, mirroring Windows Explorer.
fn usage_bar(p: Palette, space: DriveSpace, sidebar_width: f32) -> Div {
    // The item has px_3 (24) and the bar is inset by the icon (28). Subtract
    // both plus a 2 px breathing gap so the track can never leave the row.
    let track = (sidebar_width - 70.).max(12.);
    let ratio = space.used_ratio().clamp(0., 1.);
    let colour = if ratio >= 0.92 {
        p.danger
    } else if ratio >= 0.8 {
        p.warning
    } else {
        p.accent
    };
    let fill = div().h_full().w(px(track * ratio)).rounded_full();
    let fill = if ratio >= 0.8 {
        fill.bg(rgba(colour))
    } else {
        fill.bg(linear_gradient(
            90.,
            linear_color_stop(rgba(0x7d_b8_ff_ff), 0.),
            linear_color_stop(rgba(colour), 1.),
        ))
    };
    div().h(px(3.)).w(px(track)).ml(px(28.)).rounded_full().bg(rgba(0x80_8a_9e_33)).child(fill)
}

fn separator(p: Palette) -> AnyElement {
    div().h(px(1.)).my_1().mx_2().bg(rgba(p.border)).into_any_element()
}

/// A text button for dialogs. `danger` paints the destructive action in the
/// danger colour so the safe choice (Cancel) stays visually secondary.
pub(super) fn dialog_button(
    p: Palette,
    id: &'static str,
    label: &str,
    danger: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (background, foreground, hover) =
        if danger { (p.danger, 0xff_ff_ff, p.danger) } else { (p.surface_2, p.text, p.hover) };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.))
        .px_4()
        .rounded_md()
        .text_sm()
        .bg(rgba(background))
        .text_color(rgba(foreground))
        .cursor_pointer()
        .hover(move |style| style.bg(rgba(hover)))
        .child(label.to_owned())
        .on_click(on_click)
}

fn theme_name(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::System => "System theme",
        ThemeMode::Light => "Light theme",
        ThemeMode::Dark => "Dark theme",
    }
}

fn sort_key_label(key: SortKey) -> &'static str {
    match key {
        SortKey::Name => "Name",
        SortKey::Modified => "Date modified",
        SortKey::Type => "Type",
        SortKey::Size => "Size",
    }
}

fn view_icon(view: ViewMode) -> &'static str {
    match view {
        ViewMode::Details => "rows",
        ViewMode::List => "list",
        ViewMode::Small => "grid-sm",
        ViewMode::Medium => "grid-md",
        ViewMode::Large => "grid-lg",
        ViewMode::Tiles => "tiles",
    }
}

/// Splits a path into clickable `(label, path)` segments, from the root down.
fn breadcrumbs(path: &std::path::Path) -> Vec<(String, std::path::PathBuf)> {
    let mut parts: Vec<&std::path::Path> =
        path.ancestors().filter(|p| !p.as_os_str().is_empty()).collect();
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
