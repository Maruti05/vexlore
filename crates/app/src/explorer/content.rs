//! The file area: line layout for every view mode, and the item widgets.
//!
//! A "line" is one virtualised row of the list. In Details view a line is one
//! file. In the icon views a line holds as many cells as fit across the window.
//! Grouping inserts header lines. Lines are stored as ranges, not one object
//! per file, so large folders stay cheap.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, Stateful,
    Window, div, px, rgb, rgba, uniform_list,
};
use vexlore_core::format::{human_size, human_time};
use vexlore_core::{ColorLabel, Entry, GroupBy, Query, TagIndex, TagInfo};

use super::{ColumnVisibility, Explorer, Input};
use crate::settings::{ColumnWidths, ViewMode};
use crate::theme::Palette;
use crate::ui::file_icon;

/// One virtualised line of the file area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// A group heading with the number of files under it.
    Header { label: String, count: usize },
    /// `count` consecutive rows starting at row index `first`.
    Items { first: usize, count: usize },
}

/// The full list of lines for one set of rows, view and column count.
#[derive(Debug)]
pub enum Layout {
    /// No grouping: lines are computed arithmetically, so nothing is allocated per file.
    Flat { per_line: usize, rows: usize },
    /// Grouped: headers and items are stored explicitly.
    Grouped(Vec<Line>),
}

impl Layout {
    #[must_use]
    pub fn build(rows: &[Entry], group: GroupBy, per_line: usize, now: SystemTime) -> Self {
        let per_line = per_line.max(1);
        if group == GroupBy::None {
            return Self::Flat { per_line, rows: rows.len() };
        }
        let keys: Vec<(u8, String)> = rows.iter().map(|e| group.key(e, now)).collect();
        let mut lines = Vec::new();
        let mut start = 0;
        while start < rows.len() {
            let mut end = start + 1;
            while end < rows.len() && keys[end] == keys[start] {
                end += 1;
            }
            lines.push(Line::Header { label: keys[start].1.clone(), count: end - start });
            let mut first = start;
            while first < end {
                let count = (end - first).min(per_line);
                lines.push(Line::Items { first, count });
                first += count;
            }
            start = end;
        }
        Self::Grouped(lines)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Flat { per_line, rows } => rows.div_ceil(*per_line),
            Self::Grouped(lines) => lines.len(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[must_use]
    pub fn line(&self, index: usize) -> Line {
        match self {
            Self::Flat { per_line, rows } => {
                let first = index * per_line;
                Line::Items { first, count: (*per_line).min(rows - first) }
            }
            Self::Grouped(lines) => lines[index].clone(),
        }
    }

    /// The line that shows `row`, used to scroll the keyboard cursor into view.
    #[must_use]
    pub fn line_of_row(&self, row: usize) -> Option<usize> {
        match self {
            Self::Flat { per_line, rows } => (row < *rows).then_some(row / per_line),
            Self::Grouped(lines) => lines.iter().position(|line| match line {
                Line::Items { first, count } => (*first..first + count).contains(&row),
                Line::Header { .. } => false,
            }),
        }
    }
}

impl ViewMode {
    /// Height of one virtual line. Every line in a list has this height.
    #[must_use]
    pub fn line_height(self) -> f32 {
        match self {
            Self::Details => 36.,
            Self::List => 30.,
            Self::Small => 34.,
            Self::Medium => 132.,
            Self::Large => 196.,
            Self::Tiles => 76.,
        }
    }

    /// Width and height of one cell in the icon views.
    #[must_use]
    pub fn cell_size(self) -> (f32, f32) {
        match self {
            Self::Details => (0., 36.),
            Self::List => (232., 30.),
            Self::Small => (252., 34.),
            Self::Medium => (136., 132.),
            Self::Large => (184., 196.),
            Self::Tiles => (300., 76.),
        }
    }

    /// Scales badges and folder icons relative to the small-icon size.
    #[must_use]
    pub fn icon_scale(self) -> f32 {
        match self {
            Self::Medium => 1.9,
            Self::Large => 2.5,
            Self::Tiles => 1.3,
            _ => 1.0,
        }
    }

    #[must_use]
    pub fn is_grid(self) -> bool {
        self != Self::Details
    }

    /// Cells per line for a viewport that is `available` pixels wide.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn columns_for(self, available: f32) -> usize {
        if !self.is_grid() {
            return 1;
        }
        let (width, _) = self.cell_size();
        ((available / width).floor() as usize).max(1)
    }
}

/// Everything a row needs to draw itself, copied into the list closure each frame.
#[derive(Clone)]
pub struct Style {
    pub p: Palette,
    pub columns: ColumnWidths,
    pub visible: ColumnVisibility,
    pub tags: Arc<TagIndex>,
    pub view: ViewMode,
    pub search_mode: bool,
    pub needle: String,
    pub cursor: Option<usize>,
    pub selected: Arc<BTreeSet<usize>>,
    pub rename: Option<RenameState>,
}

/// The in-place name editor shown in the row/tile being renamed.
#[derive(Clone)]
pub struct RenameState {
    pub path: PathBuf,
    pub text: String,
    pub selected: bool,
}

impl Explorer {
    /// The virtualised file list. Only lines in view are built.
    pub(super) fn render_file_list(
        &self,
        p: Palette,
        rows: Arc<Vec<Entry>>,
        layout: Arc<Layout>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity();
        let rename = match &self.input {
            Some(Input::Rename(path)) => Some(RenameState {
                path: path.clone(),
                text: self.buffer.clone(),
                selected: self.buffer_selected,
            }),
            _ => None,
        };
        let (columns, visible) = self.fitted_columns();
        let style = Style {
            p,
            columns,
            visible,
            tags: Arc::clone(&self.tags),
            view: self.view,
            search_mode: self.state.search_mode,
            needle: if self.state.search_mode {
                Query::parse(&self.buffer).includes.first().cloned().unwrap_or_default()
            } else {
                String::new()
            },
            cursor: self.state.cursor,
            selected: Arc::new(self.state.selected.clone()),
            rename,
        };
        let count = layout.len();
        uniform_list("file-lines", count, move |range, _window, _cx| {
            range
                .map(|line_index| match layout.line(line_index) {
                    Line::Header { label, count } => {
                        group_header(style.p, &label, count, style.view.line_height())
                            .into_any_element()
                    }
                    Line::Items { first, .. } if style.view == ViewMode::Details => {
                        details_row(&rows[first], first, &style, view.clone()).into_any_element()
                    }
                    Line::Items { first, count } => {
                        grid_line(&rows[first..first + count], first, &style, &view)
                            .into_any_element()
                    }
                })
                .collect()
        })
        .track_scroll(self.scroll.clone())
        .flex_1()
        .w_full()
    }
}

fn group_header(p: Palette, label: &str, count: usize, height: f32) -> impl IntoElement + use<> {
    div()
        .flex()
        .items_center()
        .gap_3()
        .h(px(height))
        .px_3()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgba(p.text_muted))
        .whitespace_nowrap()
        .child(format!("{label}  ({count})"))
        .child(div().flex_1().h(px(1.)).bg(rgba(p.border)))
}

fn details_row(
    entry: &Entry,
    index: usize,
    style: &Style,
    view: Entity<Explorer>,
) -> impl IntoElement + use<> {
    let p = style.p;
    let cols = style.columns;
    let selected = style.selected.contains(&index);
    let cursor = style.cursor == Some(index);
    let name: AnyElement = match style.rename.as_ref().filter(|r| r.path == entry.path) {
        Some(rename) => rename_field(p, rename).into_any_element(),
        None => highlight(&entry.name, &style.needle, p.accent).into_any_element(),
    };
    let mut details = div().flex().flex_col().flex_1().min_w_0().child(name);
    if style.search_mode {
        let parent = entry.path.parent().map(|p| p.display().to_string()).unwrap_or_default();
        details = details.child(
            div()
                .text_xs()
                .text_color(rgba(p.text_dim))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(parent),
        );
    }
    let tag_info = style.tags.get(&entry.path);

    div()
        .id(("row", index))
        .flex()
        .items_center()
        .w_full()
        .h(px(ViewMode::Details.line_height()))
        .px_3()
        .border_l_2()
        .border_color(rgba(if cursor { p.accent } else { p.bg }))
        .cursor_pointer()
        .when(selected, |d| d.bg(rgba(p.selected)))
        .hover(|s| s.bg(rgba(p.hover)))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .w(px(cols.name))
                .min_w_0()
                .overflow_hidden()
                .child(file_icon(entry, p, 1.0))
                .when_some(tag_info.and_then(|info| info.color), |d, color| {
                    d.child(color_dot(color))
                })
                .child(details)
                .children(tag_info.and_then(|info| tag_badge(p, info))),
        )
        .when(style.visible.modified, |d| {
            d.child(cell_text(cols.modified, p.text_muted, human_time(entry.modified)))
        })
        .when(style.visible.kind, |d| {
            d.child(cell_text(cols.kind, p.text_muted, entry.type_label()))
        })
        .when(style.visible.size, |d| {
            d.child(
                div()
                    .w(px(cols.size))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .text_color(rgba(p.text_muted))
                    .child(if entry.is_dir() { "—".to_owned() } else { human_size(entry.size) }),
            )
        })
        .child(div().flex_1())
        .on_mouse_down(MouseButton::Right, context_on_right_click(view.clone(), index))
        .on_click(select_on_click(view, index))
}

fn color_dot(color: ColorLabel) -> Div {
    div().w(px(8.)).h(px(8.)).flex_none().rounded_full().bg(rgb(color.rgb()))
}

fn tag_badge(p: Palette, info: &TagInfo) -> Option<Div> {
    let first = info.tags.first()?;
    let extra = info.tags.len().saturating_sub(1);
    Some(
        div()
            .flex_none()
            .max_w(px(160.))
            .flex()
            .items_center()
            .gap_1()
            .px(px(6.))
            .h(px(18.))
            .rounded_full()
            .bg(rgba(p.surface_2))
            .text_xs()
            .text_color(rgba(p.text_muted))
            .whitespace_nowrap()
            .overflow_hidden()
            .child(format!("#{first}"))
            .when(extra > 0, |d| d.child(format!("+{extra}"))),
    )
}

fn cell_text(width: f32, color: u32, text: String) -> Div {
    div()
        .w(px(width))
        .flex_none()
        .pr_3()
        .text_color(rgba(color))
        .overflow_hidden()
        .whitespace_nowrap()
        .child(text)
}

/// One icon-view line: a horizontal run of cells.
fn grid_line(
    rows: &[Entry],
    first: usize,
    style: &Style,
    view: &Entity<Explorer>,
) -> impl IntoElement + use<> {
    let (_, height) = style.view.cell_size();
    let mut line = div().flex().items_start().w_full().h(px(height)).px_2();
    for (offset, entry) in rows.iter().enumerate() {
        line = line.child(tile(entry, first + offset, style, view.clone()));
    }
    line.child(div().flex_1())
}

/// One icon-view cell. Medium and Large stack icon over name; Small and List
/// put the icon beside the name; Tiles add the type and size underneath.
fn tile(
    entry: &Entry,
    index: usize,
    style: &Style,
    view: Entity<Explorer>,
) -> impl IntoElement + use<> {
    let p = style.p;
    let (width, height) = style.view.cell_size();
    let selected = style.selected.contains(&index);
    let cursor = style.cursor == Some(index);
    let scale = style.view.icon_scale();
    let name: AnyElement = match style.rename.as_ref().filter(|r| r.path == entry.path) {
        Some(rename) => rename_field(p, rename).into_any_element(),
        None => div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(highlight(&entry.name, &style.needle, p.accent))
            .into_any_element(),
    };

    let tag_dot = style.tags.get(&entry.path).and_then(|info| info.color).map(color_dot);
    let body = match style.view {
        ViewMode::Medium | ViewMode::Large => div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .w_full()
            .h_full()
            .child(file_icon(entry, p, scale))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .max_w_full()
                    .min_w_0()
                    .children(tag_dot)
                    .child(name),
            ),
        ViewMode::Tiles => div()
            .flex()
            .items_center()
            .gap_3()
            .w_full()
            .h_full()
            .px_2()
            .child(
                div()
                    .flex_none()
                    .w(px(44.))
                    .flex()
                    .justify_center()
                    .child(file_icon(entry, p, scale)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().flex().items_center().gap_1().children(tag_dot).child(name))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgba(p.text_muted))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(format!(
                                "{} · {}",
                                entry.type_label(),
                                if entry.is_dir() {
                                    "—".to_owned()
                                } else {
                                    human_size(entry.size)
                                }
                            )),
                    ),
            ),
        _ => div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .h_full()
            .px_2()
            .child(file_icon(entry, p, scale))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_1()
                    .min_w_0()
                    .children(tag_dot)
                    .child(name),
            ),
    };

    div()
        .id(("cell", index))
        .flex_none()
        .w(px(width))
        .h(px(height))
        .p_1()
        .rounded_md()
        .border_1()
        .border_color(rgba(if cursor { p.accent } else { p.bg }))
        .cursor_pointer()
        .when(selected, |d| d.bg(rgba(p.selected)))
        .hover(|s| s.bg(rgba(p.hover)))
        .child(body)
        .on_mouse_down(MouseButton::Right, context_on_right_click(view.clone(), index))
        .on_click(select_on_click(view, index))
}

/// The in-place editor: the current buffer, a caret, and a highlight covering
/// the whole name so typing replaces it (Windows-style). Key handling lives on
/// the explorer root; this widget only draws the state.
fn rename_field(p: Palette, rename: &RenameState) -> Stateful<Div> {
    let mut text = div()
        .min_w(px(2.))
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .child(rename.text.clone());
    if rename.selected {
        text = text.bg(rgba((p.accent << 8) | 0x55)).rounded_sm();
    }
    div()
        .id("rename-field")
        .flex()
        .items_center()
        .gap_0p5()
        .min_w_0()
        .max_w_full()
        .px_1()
        .rounded_sm()
        .bg(rgba(p.surface_2))
        .border_1()
        .border_color(rgba(p.accent))
        .cursor_text()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(text)
        .child(div().flex_none().w(px(1.5)).h(px(14.)).bg(rgba(p.accent)))
}

/// Mouse selection: single click selects, Ctrl toggles, Shift extends, double-click opens.
/// Clicking also moves keyboard focus back to the explorer.
fn select_on_click(
    view: Entity<Explorer>,
    index: usize,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        let modifiers = window.modifiers();
        let double = event.click_count() >= 2;
        view.update(cx, |this, cx| {
            window.focus(&this.focus);
            this.terminal_focused = false;
            this.click_row(index, double, modifiers.control, modifiers.shift, cx);
        });
    }
}

/// Right-clicking a row opens the context menu at the pointer and leaves an
/// existing multi-selection alone, matching Windows Explorer.
fn context_on_right_click(
    view: Entity<Explorer>,
    index: usize,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        cx.stop_propagation();
        let x = f32::from(event.position.x);
        let y = f32::from(event.position.y);
        view.update(cx, |this, cx| {
            window.focus(&this.focus);
            this.terminal_focused = false;
            this.open_context_menu(Some(index), x, y, cx);
        });
    }
}

fn highlight(name: &str, needle: &str, accent: u32) -> Div {
    let line = div().flex().whitespace_nowrap().overflow_hidden();
    match find_ci(name, needle) {
        Some((start, end)) => line
            .child(name[..start].to_owned())
            .child(
                div()
                    .text_color(rgba(accent))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_layout_packs_cells_per_line() {
        let layout = Layout::Flat { per_line: 4, rows: 10 };
        assert_eq!(layout.len(), 3);
        assert_eq!(layout.line(2), Line::Items { first: 8, count: 2 });
        assert_eq!(layout.line_of_row(9), Some(2));
    }

    #[test]
    fn grid_columns_follow_width() {
        assert_eq!(ViewMode::Large.columns_for(1000.), 5);
        assert_eq!(ViewMode::Details.columns_for(5000.), 1);
        assert_eq!(ViewMode::Tiles.columns_for(10.), 1);
    }

    #[test]
    fn find_is_case_insensitive() {
        assert_eq!(find_ci("Report.PDF", "report"), Some((0, 6)));
        assert_eq!(find_ci("abc", "z"), None);
    }
}
