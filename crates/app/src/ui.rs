//! Small reusable UI building blocks shared by the explorer views.

use gpui::prelude::*;
use gpui::{App, ClickEvent, Div, Stateful, Svg, Window, div, px, rgb, svg};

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
