//! The settings page, opened from the gear at the bottom of the sidebar.
//!
//! It is a full-window glass sheet: appearance (theme, acrylic, frost strength),
//! browsing defaults, terminal shell and version information. Every change is
//! applied immediately and saved in the background.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, MouseButton, div, px, rgba};

use super::Explorer;
use crate::settings::{ShellKind, ThemeMode, ViewMode};
use crate::theme::Palette;
use crate::ui::{chip, icon, icon_button, switch};

impl Explorer {
    pub(super) fn open_settings(&mut self, cx: &mut Context<Self>) {
        if !self.settings_open {
            self.settings_open = true;
            cx.notify();
        }
    }

    pub(super) fn close_settings(&mut self, cx: &mut Context<Self>) {
        if self.settings_open {
            self.settings_open = false;
            cx.notify();
        }
    }

    fn choose_theme(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        if self.theme_mode != mode {
            self.theme_mode = mode;
            self.persist_settings(cx);
            cx.notify();
        }
    }

    fn set_glass(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.glass != on {
            self.glass = on;
            self.applied_glass = None;
            self.persist_settings(cx);
            cx.notify();
        }
    }

    fn set_frost(&mut self, value: f32, cx: &mut Context<Self>) {
        let value = value.clamp(0.2, 1.0);
        if (self.glass_opacity - value).abs() > f32::EPSILON {
            self.glass_opacity = value;
            self.persist_settings(cx);
            cx.notify();
        }
    }

    fn toggle_hidden_setting(&mut self, cx: &mut Context<Self>) {
        self.state.show_hidden = !self.state.show_hidden;
        self.refresh(cx);
        self.persist_settings(cx);
        cx.notify();
    }

    pub(super) fn render_settings(&self, p: Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.settings_open {
            return None;
        }
        let width = (self.viewport_w - 48.).clamp(340., 640.);
        let panel_height = (self.viewport_h - 32.).max(360.);
        let body_height = (self.viewport_h - 210.).max(220.);

        let theme_control = {
            let mut row = div().flex().items_center().gap_1();
            for (index, mode) in
                [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark].into_iter().enumerate()
            {
                let label = match mode {
                    ThemeMode::System => "System",
                    ThemeMode::Light => "Light",
                    ThemeMode::Dark => "Dark",
                };
                row = row.child(chip(
                    p,
                    ("theme-choice", index),
                    label,
                    self.theme_mode == mode,
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.choose_theme(mode, cx)),
                ));
            }
            row.into_any_element()
        };

        let view_control = {
            let mut row = div().flex().items_center().gap_1().flex_wrap();
            for (index, view) in ViewMode::ALL.into_iter().enumerate() {
                row = row.child(chip(
                    p,
                    ("view-choice", index),
                    view_short_label(view),
                    self.view == view,
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.set_view(view, cx)),
                ));
            }
            row.into_any_element()
        };

        let shell_control = {
            let mut row = div().flex().items_center().gap_1().flex_wrap();
            for (index, shell) in ShellKind::ALL.into_iter().enumerate() {
                row = row.child(chip(
                    p,
                    ("shell-choice", index),
                    shell.short_label(),
                    self.terminal_shell == shell,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_terminal_shell(shell, cx);
                    }),
                ));
            }
            row.into_any_element()
        };

        let appearance = Self::section(
            p,
            "Appearance",
            vec![
                setting_row(p, "Theme", "Light, dark, or follow Windows.", theme_control),
                setting_row(
                    p,
                    "Acrylic blur",
                    "Blur the desktop behind translucent panels.",
                    switch(
                        p,
                        "glass-switch",
                        self.glass,
                        cx.listener(|this, _: &ClickEvent, _, cx| this.set_glass(!this.glass, cx)),
                    )
                    .into_any_element(),
                ),
                setting_row(
                    p,
                    "Frost strength",
                    "Higher values make the panels more opaque.",
                    self.frost_control(p, cx),
                ),
            ],
        );

        let browsing = Self::section(
            p,
            "Browsing",
            vec![
                setting_row(
                    p,
                    "Hidden and system files",
                    "Show files Windows normally hides.",
                    switch(
                        p,
                        "hidden-switch",
                        self.state.show_hidden,
                        cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_hidden_setting(cx)),
                    )
                    .into_any_element(),
                ),
                setting_row(p, "Default view", "Used for every folder.", view_control),
            ],
        );

        let terminal = Self::section(
            p,
            "Terminal",
            vec![setting_row(p, "Shell", "New terminal panes start this shell.", shell_control)],
        );

        let panel = div()
            .id("settings-panel")
            .w(px(width))
            .max_h(px(panel_height))
            .flex()
            .flex_col()
            .rounded_xl()
            .bg(rgba(p.popup))
            .border_1()
            .border_color(rgba(p.border))
            .shadow_lg()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_5()
                    .py_4()
                    .border_b_1()
                    .border_color(rgba(p.border))
                    .child(icon("settings", p.accent, 18.))
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Settings"))
                    .child(div().flex_1())
                    .child(icon_button(
                        p,
                        "settings-close",
                        "x",
                        "Close settings (Esc)",
                        true,
                        cx.listener(|this, _: &ClickEvent, _, cx| this.close_settings(cx)),
                    )),
            )
            .child(
                div()
                    .id("settings-body")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_5()
                    .py_2()
                    .max_h(px(body_height))
                    .overflow_y_scroll()
                    .child(appearance)
                    .child(browsing)
                    .child(terminal),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_5()
                    .py_3()
                    .border_t_1()
                    .border_color(rgba(p.border))
                    .text_xs()
                    .text_color(rgba(p.text_dim))
                    .child("Saved automatically  ·  Ctrl+, opens settings")
                    .child(format!("v{}  ·  Esc to close", env!("CARGO_PKG_VERSION"))),
            );

        Some(
            div()
                .id("settings-backdrop")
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
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_settings(cx)))
                .child(panel)
                .into_any_element(),
        )
    }

    fn section(p: Palette, title: &str, rows: Vec<AnyElement>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .pb_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(p.text_dim))
                    .pb_1()
                    .child(title.to_uppercase()),
            )
            .children(rows)
            .into_any_element()
    }

    /// Visual slider plus click targets. The track is a fixed width, so each
    /// step's hit area can be positioned without measuring the element first.
    fn frost_control(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        const STEPS: usize = 16;
        const TRACK: f32 = 190.;
        let value = self.glass_opacity.clamp(0.2, 1.0);
        let ratio = (value - 0.2) / 0.8;
        let knob = ratio * (TRACK - 16.);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let percent = (value * 100.).round() as u32;
        let enabled = self.glass;
        let colour = if enabled { p.accent } else { p.text_dim };

        let mut slider = div()
            .relative()
            .w(px(TRACK))
            .h(px(24.))
            .flex()
            .items_center()
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(6.))
                    .rounded_full()
                    .bg(rgba(p.surface_2)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .w(px(knob + 8.))
                    .h(px(6.))
                    .rounded_full()
                    .bg(rgba(colour)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(knob))
                    .top(px(4.))
                    .w(px(16.))
                    .h(px(16.))
                    .rounded_full()
                    .bg(rgba(p.popup))
                    .border_2()
                    .border_color(rgba(colour))
                    .shadow_sm(),
            );
        for step in 0..=STEPS {
            #[allow(clippy::cast_precision_loss)]
            let fraction = step as f32 / STEPS as f32;
            let step_value = 0.2 + fraction * 0.8;
            let left = fraction * (TRACK - 16.);
            slider = slider.child(
                div()
                    .id(("frost-step", step))
                    .absolute()
                    .left(px(left))
                    .top_0()
                    .w(px(18.))
                    .h_full()
                    .cursor_pointer()
                    .when(enabled, |d| {
                        d.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.set_frost(step_value, cx);
                        }))
                    }),
            );
        }

        div()
            .flex()
            .items_center()
            .gap_3()
            .opacity(if enabled { 1.0 } else { 0.45 })
            .child(slider)
            .child(
                div()
                    .w(px(34.))
                    .text_xs()
                    .text_color(rgba(p.text_muted))
                    .child(format!("{percent}%")),
            )
            .into_any_element()
    }
}

fn setting_row(p: Palette, title: &str, detail: &str, control: AnyElement) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .py(px(7.))
        .border_b_1()
        .border_color(rgba(p.border))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .flex_1()
                .min_w_0()
                .child(div().text_sm().text_color(rgba(p.text)).child(title.to_owned()))
                .child(div().text_xs().text_color(rgba(p.text_dim)).child(detail.to_owned())),
        )
        .child(control)
        .into_any_element()
}

fn view_short_label(view: ViewMode) -> &'static str {
    match view {
        ViewMode::Details => "Details",
        ViewMode::List => "List",
        ViewMode::Small => "Small",
        ViewMode::Medium => "Medium",
        ViewMode::Large => "Large",
        ViewMode::Tiles => "Tiles",
    }
}
