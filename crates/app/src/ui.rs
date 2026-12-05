//! Small reusable UI building blocks shared by the explorer views.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Div, FontWeight, MouseButton, ObjectFit, Stateful, StyledImage,
    Svg, Window, div, img, px, rgb, svg,
};
use vexlore_core::filetype::{brand_icon, style_for};
use vexlore_core::{Entry, EntryKind};

use crate::theme::Palette;

/// A bundled SVG icon. `name` is the file stem under `assets/icons/`.
#[must_use]
pub fn icon(name: &str, color: u32, size: f32) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .w(px(size))
        .h(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// Square, hover-highlighted button that shows only an icon.
/// Disabled buttons are dimmed and ignore clicks.
#[must_use]
pub fn icon_button(
    p: Palette,
    id: impl Into<gpui::ElementId>,
    name: &str,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(32.))
        .h(px(32.))
        .rounded_md()
        .child(icon(name, if enabled { p.icon } else { p.text_dim }, 16.));
    if enabled {
        base.cursor_pointer().hover(|style| style.bg(rgb(p.hover))).on_click(on_click)
    } else {
        base.opacity(0.4)
    }
}

/// Icon + label button for the command bar. Disabled buttons are dimmed.
#[must_use]
pub fn command_button(
    p: Palette,
    id: impl Into<gpui::ElementId>,
    name: &str,
    label: &str,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(px(32.))
        .px_2()
        .rounded_md()
        .text_sm()
        .text_color(rgb(if enabled { p.text } else { p.text_dim }))
        .child(icon(name, if enabled { p.icon } else { p.text_dim }, 16.))
        .child(label.to_owned());
    if enabled {
        base.cursor_pointer().hover(|style| style.bg(rgb(p.hover))).on_click(on_click)
    } else {
        base
    }
}

/// Command-bar dropdown ("Sort", "Group by", "View"). Its mouse-down stops
/// propagation so the menu's click-outside handler does not close it first.
#[must_use]
pub fn dropdown_button(
    p: Palette,
    id: impl Into<gpui::ElementId>,
    name: &str,
    label: &str,
    open: bool,
    width: f32,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap_2()
        .w(px(width))
        .h(px(32.))
        .px_2()
        .rounded_md()
        .text_sm()
        .cursor_pointer()
        .bg(rgb(if open { p.selected } else { p.surface }))
        .border_1()
        .border_color(rgb(if open { p.accent } else { p.border }))
        .hover(|style| style.bg(rgb(p.hover)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(on_click)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .overflow_hidden()
                .child(icon(name, p.icon, 16.))
                .child(div().whitespace_nowrap().child(label.to_owned())),
        )
        .child(icon("chevron-down", p.text_muted, 12.))
}

/// One row in a dropdown menu. `checked` shows a tick on the left.
#[must_use]
pub fn menu_item(
    p: Palette,
    id: impl Into<gpui::ElementId>,
    label: &str,
    checked: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(px(32.))
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .text_sm()
        .hover(|style| style.bg(rgb(p.hover)))
        .child(div().w(px(16.)).flex_none().children(checked.then(|| icon("check", p.accent, 14.))))
        .child(label.to_owned())
        .on_click(on_click)
}

/// One row of the right-click context menu: icon, label and an optional shortcut.
/// Disabled rows stay visible but are dimmed and ignore clicks.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn context_menu_item(
    p: Palette,
    id: impl Into<gpui::ElementId>,
    name: &str,
    label: &str,
    shortcut: Option<&str>,
    enabled: bool,
    danger: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let color = if !enabled {
        p.text_dim
    } else if danger {
        p.danger
    } else {
        p.text
    };
    let base = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(px(28.))
        .px_2()
        .rounded_md()
        .text_sm()
        .text_color(rgb(color))
        .child(icon(name, color, 15.))
        .child(div().flex_1().min_w_0().whitespace_nowrap().child(label.to_owned()))
        .child(
            div()
                .text_xs()
                .text_color(rgb(p.text_dim))
                .whitespace_nowrap()
                .children(shortcut.map(str::to_owned)),
        );
    if enabled {
        base.cursor_pointer().hover(|style| style.bg(rgb(p.hover))).on_click(on_click)
    } else {
        base.opacity(0.55)
    }
}

/// Uppercase caption used above sidebar groups.
#[must_use]
pub fn section_label(p: Palette, text: &str) -> Div {
    div()
        .px_3()
        .pt_3()
        .pb_1()
        .text_xs()
        .text_color(rgb(p.text_dim))
        .whitespace_nowrap()
        .child(text.to_uppercase())
}

/// Thin vertical separator between command-bar groups.
#[must_use]
pub fn vertical_divider(p: Palette) -> Div {
    div().w(px(1.)).h(px(20.)).mx_1().bg(rgb(p.border))
}

/// Draws a file's icon: a coloured type badge for known file types, the
/// folder/drive/link icon for those kinds, and a generic document otherwise.
/// `scale` enlarges everything for the icon views.
#[must_use]
pub fn file_icon(entry: &Entry, p: Palette, scale: f32) -> AnyElement {
    match entry.kind {
        EntryKind::Drive => icon("hard-drive", p.icon_drive, 18. * scale).into_any_element(),
        EntryKind::Directory => icon("folder", p.icon_folder, 20. * scale).into_any_element(),
        EntryKind::Symlink => icon("link", p.icon, 18. * scale).into_any_element(),
        EntryKind::File => {
            if let Some(asset) = brand_icon(entry) {
                return img(format!("icons/{asset}.svg"))
                    .w(px(18. * scale))
                    .h(px(18. * scale))
                    .flex_none()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element();
            }
            let style = style_for(entry);
            if style.badge.is_empty() {
                icon("file", p.icon, 18. * scale).into_any_element()
            } else {
                badge(style.badge, style.color, scale).into_any_element()
            }
        }
    }
}

fn badge(label: &str, color: u32, scale: f32) -> Div {
    // Dark text on light badges, white text on dark ones, so every label stays legible.
    let channel = |shift: u32| f32::from(u8::try_from((color >> shift) & 0xff).unwrap_or(0));
    let luminance = 0.299 * channel(16) + 0.587 * channel(8) + 0.114 * channel(0);
    let text = if luminance > 150. { 0x1a_1a_1a } else { 0xff_ff_ff };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(30. * scale))
        .h(px(18. * scale))
        .px(px(3. * scale))
        .rounded(px(4. * scale))
        .bg(rgb(color))
        .text_color(rgb(text))
        .font_weight(FontWeight::BOLD)
        .text_size(px(9. * scale))
        .whitespace_nowrap()
        .child(label.to_owned())
}
