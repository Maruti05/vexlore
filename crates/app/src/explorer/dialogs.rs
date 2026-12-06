//! Checksum and verify-copy dialogs.
//!
//! Hashing runs on a background executor; the dialog opens immediately with a
//! calm "computing" state, then fills in. A failure is shown inside the dialog
//! instead of replacing the file listing with an error.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, ElementId, FontWeight, MouseButton, SharedString, div, px,
    rgba,
};
use vexlore_core::error::describe_io_error;
use vexlore_fs::hash::{Algorithm, Checksums};
use vexlore_fs::hash_file;

use super::Explorer;
use super::chrome::dialog_button;
use crate::theme::Palette;
use crate::ui::{icon, icon_button};

/// One source → destination pair remembered from the last paste.
#[derive(Debug, Clone)]
pub(super) struct CopyPair {
    pub source: PathBuf,
    pub dest: PathBuf,
}

#[derive(Debug)]
pub(super) struct ChecksumDialog {
    pub name: String,
    pub running: bool,
    pub result: Option<Checksums>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum VerifyStatus {
    Pending,
    Match,
    Mismatch,
    Failed,
}

#[derive(Debug)]
pub(super) struct VerifyItem {
    pub name: String,
    pub status: VerifyStatus,
    pub detail: Option<String>,
}

#[derive(Debug)]
pub(super) struct VerifyDialog {
    pub total: usize,
    pub done: usize,
    pub items: Vec<VerifyItem>,
}

impl Explorer {
    pub(super) fn open_checksum_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.state.single_selected() else {
            return;
        };
        if entry.is_dir() {
            return;
        }
        let path = entry.path;
        let name = entry.name;
        self.checksum =
            Some(ChecksumDialog { name: name.clone(), running: true, result: None, error: None });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let path_for_work = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move { vexlore_fs::hash::checksums(&path_for_work) })
                .await;
            this.update(cx, |this, cx| {
                let Some(dialog) = &mut this.checksum else {
                    return;
                };
                dialog.running = false;
                match result {
                    Ok(checksums) => dialog.result = Some(checksums),
                    Err(err) => {
                        dialog.error = Some(
                            describe_io_error(
                                &std::io::Error::other(err.to_string()),
                                "Computing checksums",
                            )
                            .detail,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn close_checksum_dialog(&mut self, cx: &mut Context<Self>) {
        if self.checksum.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn copy_checksum(&mut self, algorithm: Algorithm, cx: &mut Context<Self>) {
        let Some(checksums) = self.checksum.as_ref().and_then(|dialog| dialog.result.as_ref())
        else {
            return;
        };
        let value = match algorithm {
            Algorithm::Sha256 => checksums.sha256.clone(),
            Algorithm::Md5 => checksums.md5.clone(),
        };
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
        self.status = Some(format!("{} copied", algorithm.label()));
        cx.notify();
    }

    pub(super) fn open_verify_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(pairs) = self.last_copy.clone() else {
            return;
        };
        if pairs.is_empty() {
            return;
        }
        let total = pairs.len();
        self.verify = Some(VerifyDialog {
            total,
            done: 0,
            items: pairs
                .iter()
                .map(|pair| VerifyItem {
                    name: pair.dest.file_name().map_or_else(
                        || pair.dest.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    ),
                    status: VerifyStatus::Pending,
                    detail: None,
                })
                .collect(),
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    pairs
                        .into_iter()
                        .map(|pair| {
                            let source = hash_file(&pair.source, Algorithm::Sha256);
                            let dest = hash_file(&pair.dest, Algorithm::Sha256);
                            match (source, dest) {
                                (Ok(source), Ok(dest)) if source == dest => {
                                    (VerifyStatus::Match, None)
                                }
                                (Ok(_), Ok(_)) => {
                                    (VerifyStatus::Mismatch, Some("Digests differ".to_owned()))
                                }
                                (Err(err), _) | (_, Err(err)) => {
                                    (VerifyStatus::Failed, Some(err.to_string()))
                                }
                            }
                        })
                        .collect::<Vec<(VerifyStatus, Option<String>)>>()
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(dialog) = &mut this.verify {
                    for (item, (status, detail)) in dialog.items.iter_mut().zip(result) {
                        item.status = status;
                        item.detail = detail;
                    }
                    dialog.done = dialog.total;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn close_verify_dialog(&mut self, cx: &mut Context<Self>) {
        if self.verify.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn render_checksum_dialog(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dialog = self.checksum.as_ref()?;
        let mut rows = Vec::new();
        if dialog.running {
            rows.push(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_color(rgba(p.text_muted))
                    .child(icon("refresh-cw", p.accent, 16.))
                    .child("Reading the file and computing both digests…")
                    .into_any_element(),
            );
        }
        if let Some(error) = &dialog.error {
            rows.push(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .text_color(rgba(p.danger))
                    .child(icon("alert-triangle", p.danger, 16.))
                    .child(error.clone())
                    .into_any_element(),
            );
        }
        if let Some(checksums) = &dialog.result {
            rows.push(checksum_row(p, "SHA-256", &checksums.sha256, Algorithm::Sha256, cx));
            rows.push(checksum_row(p, "MD5", &checksums.md5, Algorithm::Md5, cx));
        }
        Some(modal(
            p,
            "checksum-panel",
            div().flex().items_center().gap_3().child(icon("hash", p.accent, 24.)).child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div().text_lg().font_weight(FontWeight::SEMIBOLD).child("File checksums"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgba(p.text_muted))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(dialog.name.clone()),
                    ),
            ),
            div().flex().flex_col().gap_3().children(rows),
            dialog_button(
                p,
                "checksum-close",
                "Close",
                false,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.close_checksum_dialog(cx);
                }),
            ),
            cx,
        ))
    }

    pub(super) fn render_verify_dialog(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dialog = self.verify.as_ref()?;
        let (matched, mismatched, failed) =
            dialog.items.iter().fold((0, 0, 0), |acc, item| match item.status {
                VerifyStatus::Match => (acc.0 + 1, acc.1, acc.2),
                VerifyStatus::Mismatch => (acc.0, acc.1 + 1, acc.2),
                VerifyStatus::Failed => (acc.0, acc.1, acc.2 + 1),
                VerifyStatus::Pending => acc,
            });
        let summary = if dialog.done < dialog.total {
            format!("Checking {} of {} files…", dialog.done + 1, dialog.total)
        } else if mismatched == 0 && failed == 0 {
            format!("All {matched} copied file(s) match their sources.")
        } else {
            format!("{matched} matching · {mismatched} different · {failed} unreadable")
        };

        let rows: Vec<AnyElement> = dialog
            .items
            .iter()
            .map(|item| {
                let (color, glyph) = match item.status {
                    VerifyStatus::Match => (0x4c_af_50, "check"),
                    VerifyStatus::Mismatch => (p.danger, "x"),
                    VerifyStatus::Failed => (p.warning, "alert-triangle"),
                    VerifyStatus::Pending => (p.text_dim, "refresh-cw"),
                };
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .py_1()
                    .child(icon(glyph, color, 15.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_color(rgba(if item.status == VerifyStatus::Pending {
                                p.text_muted
                            } else {
                                p.text
                            }))
                            .child(item.name.clone()),
                    )
                    .children(item.detail.as_ref().map(|detail| {
                        div().text_xs().text_color(rgba(color)).child(detail.clone())
                    }))
                    .into_any_element()
            })
            .collect();

        Some(modal(
            p,
            "verify-panel",
            div().flex().items_center().gap_3().child(icon("badge-check", p.accent, 24.)).child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Verify copy"))
                    .child(div().text_xs().text_color(rgba(p.text_muted)).child(summary)),
            ),
            div().flex().flex_col().max_h(px(320.)).overflow_hidden().children(rows),
            dialog_button(
                p,
                "verify-close",
                "Close",
                false,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.close_verify_dialog(cx);
                }),
            ),
            cx,
        ))
    }
}

fn checksum_row(
    p: Palette,
    label: &str,
    value: &str,
    algorithm: Algorithm,
    cx: &mut Context<Explorer>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .p_2()
        .rounded_md()
        .bg(rgba(p.surface_2))
        .child(
            div()
                .w(px(70.))
                .flex_none()
                .text_xs()
                .text_color(rgba(p.text_muted))
                .child(label.to_owned()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family("Consolas")
                .text_xs()
                .text_color(rgba(p.text))
                .child(SharedString::from(value.to_owned())),
        )
        .child(icon_button(
            p,
            ("copy-checksum", usize::from(matches!(algorithm, Algorithm::Md5))),
            "copy",
            if matches!(algorithm, Algorithm::Md5) { "Copy MD5" } else { "Copy SHA-256" },
            true,
            cx.listener(move |this, _: &ClickEvent, _, cx| this.copy_checksum(algorithm, cx)),
        ))
        .into_any_element()
}

/// Builds the dimmed backdrop and centered panel shared by both dialogs.
fn modal(
    p: Palette,
    id: &'static str,
    heading: impl IntoElement,
    body: impl IntoElement,
    footer: impl IntoElement,
    cx: &mut Context<Explorer>,
) -> AnyElement {
    div()
        .id((ElementId::from("modal-backdrop"), id))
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
        .on_click(cx.listener(|_this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
        }))
        .child(
            div()
                .id((ElementId::from("modal-panel"), id))
                .w(px(620.))
                .p_5()
                .flex()
                .flex_col()
                .gap_4()
                .rounded_xl()
                .bg(rgba(p.popup))
                .border_1()
                .border_color(rgba(p.border))
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(heading)
                .child(body)
                .child(div().flex().justify_end().child(footer)),
        )
        .into_any_element()
}
