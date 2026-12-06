//! Small reusable UI building blocks shared by the explorer views.

use gpui::prelude::*;
use gpui::{
    AnyElement, AnyView, App, AppContext, ClickEvent, Div, FontWeight, MouseButton, ObjectFit,
    Render, Stateful, StyledImage, Svg, Window, div, img, px, rgb, rgba, svg,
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
        .text_color(rgba(color))
}

/// A compact text tooltip shown after resting on a control.
struct Tip {
    p: Palette,
    text: String,
}

impl Render for Tip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgba(self.p.popup))
            .border_1()
            .border_color(rgba(self.p.border))
            .shadow_md()
            .text_xs()
            .text_color(rgba(self.p.text))
            .whitespace_nowrap()
            .child(self.text.clone())
    }
}

/// Builds the closure `Div::tooltip` expects, so every control can share the
/// same compact style without repeating the view definition.
pub(crate) fn tip(p: Palette, text: &str) -> impl Fn(&mut Window, &mut App) -> AnyView + use<> {
    let text = text.to_owned();
    move |_window, cx| {
        let text = text.clone();
        cx.new(|_| Tip { p, text }).into()
    }
}

/// Square, hover-highlighted button that shows only an icon.
/// `tooltip_text` appears on hover, so icon-only controls stay understandable.
/// Disabled buttons are dimmed, ignore clicks, and still explain themselves.
#[must_use]
pub fn icon_button(
    p: Palette,
    id: impl Into<gpui::ElementId>,
    name: &str,
    tooltip_text: &str,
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
        .tooltip(tip(p, tooltip_text))
        .child(icon(name, if enabled { p.icon } else { p.text_dim }, 16.));
    if enabled {
        base.cursor_pointer().hover(|style| style.bg(rgba(p.hover))).on_click(on_click)
    } else {
        base.opacity(0.4)
    }
}

/// Icon button for the command bar. `tooltip_text` is shown on hover and
/// usually includes the keyboard shortcut.
#[must_use]
pub fn command_button(
    p: Palette,
    id: impl Into<gpui::ElementId>,
    name: &str,
    tooltip_text: &str,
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
        .tooltip(tip(p, tooltip_text))
        .child(icon(name, if enabled { p.icon } else { p.text_dim }, 16.));
    if enabled {
        base.cursor_pointer().hover(|style| style.bg(rgba(p.hover))).on_click(on_click)
    } else {
        base
    }
}

/// Icon-only command-bar dropdown. The small chevron marks it as a menu and
/// the tooltip names the current choice.
#[must_use]
pub fn dropdown_button(
    p: Palette,
    id: impl Into<gpui::ElementId>,
    name: &str,
    tooltip_text: &str,
    open: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut button = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap_1()
        .w(px(40.))
        .h(px(32.))
        .rounded_md()
        .cursor_pointer()
        .bg(rgba(if open { p.selected } else { p.surface }))
        .border_1()
        .border_color(rgba(if open { p.accent } else { p.surface }))
        .hover(|style| style.bg(rgba(p.hover)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(on_click)
        .child(icon(name, p.icon, 16.))
        .child(icon("chevron-down", p.text_muted, 10.));
    if !tooltip_text.is_empty() {
        button = button.tooltip(tip(p, tooltip_text));
    }
    button
}

/// Compact on/off switch used by the settings page.
#[must_use]
pub fn switch(
    p: Palette,
    id: impl Into<gpui::ElementId>,
    on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let knob = if on { 20. } else { 4. };
    div()
        .id(id)
        .relative()
        .w(px(38.))
        .h(px(22.))
        .rounded_full()
        .cursor_pointer()
        .bg(rgba(if on { p.accent } else { p.surface_2 }))
        .border_1()
        .border_color(rgba(if on { p.accent } else { p.border }))
        .child(
            div()
                .absolute()
                .left(px(knob))
                .top(px(3.))
                .w(px(14.))
                .h(px(14.))
                .rounded_full()
                .bg(rgb(0xff_ff_ff))
                .shadow_sm(),
        )
        .on_click(on_click)
}

/// Small selectable pill used for theme, view and shell choices.
#[must_use]
pub fn chip(
    p: Palette,
    id: impl Into<gpui::ElementId>,
    label: &str,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(26.))
        .px_3()
        .rounded_md()
        .text_xs()
        .cursor_pointer()
        .when(selected, |d| d.bg(rgba(p.accent)).text_color(rgb(0xff_ff_ff)))
        .when(!selected, |d| {
            d.bg(rgba(p.surface_2))
                .text_color(rgba(p.text_muted))
                .hover(|style| style.bg(rgba(p.hover)))
        })
        .child(label.to_owned())
        .on_click(on_click)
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
        .hover(|style| style.bg(rgba(p.hover)))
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
        .text_color(rgba(color))
        .child(icon(name, color, 15.))
        .child(div().flex_1().min_w_0().whitespace_nowrap().child(label.to_owned()))
        .child(
            div()
                .text_xs()
                .text_color(rgba(p.text_dim))
                .whitespace_nowrap()
                .children(shortcut.map(str::to_owned)),
        );
    if enabled {
        base.cursor_pointer().hover(|style| style.bg(rgba(p.hover))).on_click(on_click)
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
        .text_color(rgba(p.text_dim))
        .whitespace_nowrap()
        .child(text.to_uppercase())
}

/// Thin vertical separator between command-bar groups.
#[must_use]
pub fn vertical_divider(p: Palette) -> Div {
    div().w(px(1.)).h(px(20.)).mx_1().bg(rgba(p.border))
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
