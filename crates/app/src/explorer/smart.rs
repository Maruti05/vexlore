//! Smart folders: named, saved queries shown in the sidebar.
//!
//! Creating one opens a small page with a name and a query. Clicking a saved
//! folder navigates to its scope (the current folder at creation time, or the
//! home folder) and starts the streaming recursive search.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, MouseButton, div, px, rgba};
use vexlore_core::Query;

use super::Explorer;
use super::chrome::dialog_button;
use crate::settings::SmartFolder;
use crate::state::Location;
use crate::theme::Palette;
use crate::ui::icon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SmartField {
    Name,
    Query,
}

#[derive(Debug, Clone)]
pub(super) struct SmartDialog {
    pub name: String,
    pub query: String,
    pub scope: Option<std::path::PathBuf>,
    pub field: SmartField,
}

impl Explorer {
    pub(super) fn open_smart_dialog(&mut self, cx: &mut Context<Self>) {
        let query = if self.state.search_mode { self.buffer.clone() } else { String::new() };
        let scope = match &self.state.location {
            Location::Folder(path) => Some(path.clone()),
            Location::ThisPc => dirs::home_dir(),
        };
        self.smart_dialog =
            Some(SmartDialog { name: String::new(), query, scope, field: SmartField::Name });
        cx.notify();
    }

    pub(super) fn close_smart_dialog(&mut self, cx: &mut Context<Self>) {
        if self.smart_dialog.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn save_smart_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.smart_dialog.take() else {
            return;
        };
        let name = dialog.name.trim().to_owned();
        let query = dialog.query.trim().to_owned();
        if name.is_empty() || query.is_empty() {
            self.report(vexlore_core::UserError::new(
                "Smart folder needs a name and query",
                "Type a name and a query such as `>100mb` or `type:image modified:thisweek`.",
                vexlore_core::Severity::Info,
            ));
            self.smart_dialog =
                Some(SmartDialog { name, query, scope: dialog.scope, field: SmartField::Name });
            cx.notify();
            return;
        }
        self.smart_folders.push(SmartFolder { name: name.clone(), query, scope: dialog.scope });
        self.persist_settings(cx);
        self.status = Some(format!("Saved smart folder {name}"));
        cx.notify();
    }

    pub(super) fn delete_smart_folder(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.smart_folders.len() {
            return;
        }
        let removed = self.smart_folders.remove(index);
        if self.active_smart == Some(index) {
            self.active_smart = None;
        } else if let Some(active) = self.active_smart
            && active > index
        {
            self.active_smart = Some(active - 1);
        }
        self.persist_settings(cx);
        self.status = Some(format!("Deleted smart folder {}", removed.name));
        cx.notify();
    }

    pub(super) fn open_smart_folder(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(folder) = self.smart_folders.get(index).cloned() else {
            return;
        };
        let root =
            folder.scope.clone().or_else(dirs::home_dir).or_else(|| match &self.state.location {
                Location::Folder(path) => Some(path.clone()),
                Location::ThisPc => None,
            });
        let Some(root) = root else {
            self.report(vexlore_core::UserError::new(
                "Smart folder has no location",
                "Open a folder once, then create the smart folder again.",
                vexlore_core::Severity::Info,
            ));
            return;
        };
        self.navigate(Location::Folder(root.clone()), true, cx);
        self.buffer.clone_from(&folder.query);
        self.start_search_at(root, Query::parse(&folder.query), cx);
        self.active_smart = Some(index);
        self.active_color = None;
        self.status = Some(format!("Smart folder: {}", folder.name));
        cx.notify();
    }

    pub(super) fn smart_dialog_key(
        &mut self,
        key: &str,
        _command: bool,
        typed: Option<&str>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(dialog) = self.smart_dialog.as_mut() else {
            return false;
        };
        match key {
            "escape" => {
                self.close_smart_dialog(cx);
                true
            }
            "enter" => {
                self.save_smart_dialog(cx);
                true
            }
            "tab" => {
                dialog.field = match dialog.field {
                    SmartField::Name => SmartField::Query,
                    SmartField::Query => SmartField::Name,
                };
                cx.notify();
                true
            }
            "backspace" => {
                match dialog.field {
                    SmartField::Name => {
                        dialog.name.pop();
                    }
                    SmartField::Query => {
                        dialog.query.pop();
                    }
                }
                cx.notify();
                true
            }
            _ => {
                if let Some(text) = typed {
                    match dialog.field {
                        SmartField::Name => dialog.name.push_str(text),
                        SmartField::Query => dialog.query.push_str(text),
                    }
                    cx.notify();
                }
                true
            }
        }
    }

    pub(super) fn render_smart_dialog(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dialog = self.smart_dialog.as_ref()?;
        let panel = div()
            .id("smart-dialog")
            .w(px(500.))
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
                    .child(icon("search", p.accent, 18.))
                    .child(
                        div()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("New smart folder"),
                            )
                            .child(div().text_xs().text_color(rgba(p.text_dim)).child(
                                match &dialog.scope {
                                    Some(scope) => format!("Searches {}", scope.display()),
                                    None => "Searches your home folder".to_owned(),
                                },
                            )),
                    )
                    .child(div().flex_1())
                    .child(crate::ui::icon_button(
                        p,
                        "smart-close",
                        "x",
                        "Close (Esc)",
                        true,
                        cx.listener(|this, _: &ClickEvent, _, cx| this.close_smart_dialog(cx)),
                    )),
            )
            .child(self.smart_field(
                p,
                "smart-name",
                "NAME",
                "e.g. Large downloads",
                &dialog.name,
                dialog.field == SmartField::Name,
                SmartField::Name,
                cx,
            ))
            .child(self.smart_field(
                p,
                "smart-query",
                "QUERY",
                "e.g. >100mb  ·  type:image modified:thisweek  ·  untagged",
                &dialog.query,
                dialog.field == SmartField::Query,
                SmartField::Query,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgba(p.text_dim))
                            .child("Tab switches fields · Enter saves · Esc cancels"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(dialog_button(
                                p,
                                "smart-cancel",
                                "Cancel",
                                false,
                                cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.close_smart_dialog(cx);
                                }),
                            ))
                            .child(dialog_button(
                                p,
                                "smart-save",
                                "Save",
                                false,
                                cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.save_smart_dialog(cx);
                                }),
                            )),
                    ),
            );

        Some(
            div()
                .id("smart-backdrop")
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
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_smart_dialog(cx)))
                .child(panel)
                .into_any_element(),
        )
    }

    #[allow(clippy::too_many_arguments, clippy::unused_self)]
    fn smart_field(
        &self,
        p: Palette,
        id: &'static str,
        label: &str,
        placeholder: &str,
        value: &str,
        active: bool,
        field: SmartField,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(p.text_dim))
                    .child(label.to_owned()),
            )
            .child(
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .h(px(36.))
                    .px_3()
                    .rounded_md()
                    .bg(rgba(p.surface_2))
                    .border_1()
                    .border_color(rgba(if active { p.accent } else { p.border }))
                    .cursor_text()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(dialog) = &mut this.smart_dialog {
                            dialog.field = field;
                        }
                        cx.notify();
                    }))
                    .child(if value.is_empty() {
                        div().text_color(rgba(p.text_dim)).child(placeholder.to_owned())
                    } else {
                        div().child(format!("{value}▏"))
                    }),
            )
            .into_any_element()
    }

    /// Small caption under a smart-folder row in the sidebar.
    /// `true` while the saved query's results are on screen.
    pub(super) fn is_smart_active(&self, index: usize) -> bool {
        self.active_smart == Some(index) && self.state.search_mode
    }
}
