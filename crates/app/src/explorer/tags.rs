//! The tag and colour-label editor.
//!
//! A single dialog edits the whole selection: colour swatches, a comma
//! separated tag field, and Save/Cancel. Tags are applied to every selected
//! path and persisted in `metadata.toml`.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, MouseButton, div, px, rgb, rgba};
use vexlore_core::{ColorLabel, TagInfo};

use super::Explorer;
use super::chrome::dialog_button;
use crate::theme::Palette;
use crate::ui::icon;

/// Open tag editor state.
#[derive(Debug, Clone)]
pub struct TagDialog {
    pub paths: Vec<PathBuf>,
    pub tags: String,
    pub color: Option<ColorLabel>,
}

impl Explorer {
    pub(super) fn open_tag_dialog(&mut self, cx: &mut Context<Self>) {
        let paths = self.selected_paths();
        if paths.is_empty() {
            return;
        }
        let (tags, color) = self
            .tags
            .get(&paths[0])
            .map_or_else(|| (String::new(), None), |info| (info.tags.join(", "), info.color));
        self.tag_dialog = Some(TagDialog { paths, tags, color });
        cx.notify();
    }

    pub(super) fn close_tag_dialog(&mut self, cx: &mut Context<Self>) {
        if self.tag_dialog.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn save_tag_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.tag_dialog.take() else {
            return;
        };
        let mut info = TagInfo { tags: Vec::new(), color: dialog.color };
        info.extend_tags(dialog.tags.split(','));
        let count = dialog.paths.len();
        let mut index = (*self.tags).clone();
        for path in dialog.paths {
            index.set(path, info.clone());
        }
        self.tags = Arc::new(index);
        self.persist_tags(cx);
        self.status =
            Some(format!("{} tag(s) and colour updated on {count} item(s)", info.tags.len()));
        if self.state.search_mode {
            let active = self.active_smart;
            self.run_search(cx);
            self.active_smart = active;
        }
        cx.notify();
    }

    /// Saves the tag index in the background; failures are logged, never fatal.
    pub(crate) fn persist_tags(&self, cx: &mut Context<Self>) {
        let index = Arc::clone(&self.tags);
        cx.background_executor()
            .spawn(async move {
                if let Err(err) = crate::metadata::save(&index) {
                    tracing::warn!(error = %err, "could not save file tags");
                }
            })
            .detach();
    }

    pub(super) fn tag_dialog_key(
        &mut self,
        key: &str,
        command: bool,
        typed: Option<&str>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(dialog) = self.tag_dialog.as_mut() else {
            return false;
        };
        match key {
            "escape" => {
                self.close_tag_dialog(cx);
                true
            }
            "enter" => {
                self.save_tag_dialog(cx);
                true
            }
            "backspace" => {
                dialog.tags.pop();
                cx.notify();
                true
            }
            _ => {
                if !command && let Some(text) = typed {
                    dialog.tags.push_str(text);
                    cx.notify();
                    return true;
                }
                true
            }
        }
    }

    pub(super) fn set_tag_color(&mut self, color: Option<ColorLabel>, cx: &mut Context<Self>) {
        if let Some(dialog) = &mut self.tag_dialog {
            dialog.color = color;
            cx.notify();
        }
    }

    pub(super) fn render_tag_dialog(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dialog = self.tag_dialog.as_ref()?;
        let count = dialog.paths.len();
        let title = if count == 1 {
            dialog.paths[0]
                .file_name()
                .map_or_else(|| "1 item".to_owned(), |n| n.to_string_lossy().into_owned())
        } else {
            format!("{count} selected items")
        };

        let mut colors = div().flex().items_center().gap_2().flex_wrap();
        colors = colors.child(self.color_swatch(p, None, dialog.color.is_none(), cx));
        for color in ColorLabel::ALL {
            colors =
                colors.child(self.color_swatch(p, Some(color), dialog.color == Some(color), cx));
        }

        let panel = div()
            .id("tag-dialog")
            .w(px(480.))
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .rounded_xl()
            .bg(rgba(p.popup))
            .border_1()
            .border_color(rgba(p.border))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(icon("tag", p.accent, 18.))
                    .child(
                        div()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Tags and colour label"),
                            )
                            .child(div().text_xs().text_color(rgba(p.text_dim)).child(title)),
                    )
                    .child(div().flex_1())
                    .child(crate::ui::icon_button(
                        p,
                        "tag-close",
                        "x",
                        "Close (Esc)",
                        true,
                        cx.listener(|this, _: &ClickEvent, _, cx| this.close_tag_dialog(cx)),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgba(p.text_dim))
                            .child("COLOUR"),
                    )
                    .child(colors),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgba(p.text_dim))
                            .child("TAGS"),
                    )
                    .child(
                        div()
                            .id("tag-input")
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(px(36.))
                            .px_3()
                            .rounded_md()
                            .bg(rgba(p.surface_2))
                            .border_1()
                            .border_color(rgba(p.accent))
                            .cursor_text()
                            .child(icon("tag", p.text_dim, 14.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(if dialog.tags.is_empty() {
                                        "work, urgent".to_owned()
                                    } else {
                                        format!("{}▏", dialog.tags)
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgba(p.text_dim))
                            .child("Separate tags with commas. Enter saves, Esc cancels."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(dialog_button(
                        p,
                        "tag-cancel",
                        "Cancel",
                        false,
                        cx.listener(|this, _: &ClickEvent, _, cx| this.close_tag_dialog(cx)),
                    ))
                    .child(dialog_button(
                        p,
                        "tag-save",
                        "Save",
                        false,
                        cx.listener(|this, _: &ClickEvent, _, cx| this.save_tag_dialog(cx)),
                    )),
            );

        Some(
            div()
                .id("tag-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x00_00_00_66))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_tag_dialog(cx)))
                .child(panel)
                .into_any_element(),
        )
    }

    #[allow(clippy::unused_self)]
    fn color_swatch(
        &self,
        p: Palette,
        color: Option<ColorLabel>,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fill = color.map_or_else(|| p.surface_2, ColorLabel::rgb);
        div()
            .id(("swatch", color.map_or(0, |color| color as usize + 1)))
            .flex()
            .items_center()
            .justify_center()
            .w(px(26.))
            .h(px(26.))
            .rounded_full()
            .cursor_pointer()
            .bg(rgba(fill))
            .border_2()
            .border_color(rgba(if selected { p.accent } else { p.border }))
            .text_xs()
            .text_color(rgb(0xff_ff_ff))
            .child(if color.is_none() {
                "∅".to_owned()
            } else if selected {
                "✓".to_owned()
            } else {
                String::new()
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.set_tag_color(color, cx);
            }))
            .into_any_element()
    }
}
