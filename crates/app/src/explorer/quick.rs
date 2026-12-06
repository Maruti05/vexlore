//! Global quick search.
//!
//! `Ctrl+Alt+Space` is registered system-wide. Pressing it brings Vexlore to
//! the foreground and opens a centered search overlay that streams results from
//! the folder that is currently open (or the home folder when "This PC" is
//! shown). Enter navigates straight to the match.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use gpui::prelude::*;
use gpui::{AnyElement, Context, MouseButton, Window, div, px, rgba};
use vexlore_core::{Entry, Query};
use vexlore_search::{SearchEvent, SearchHandle, SearchRequest};

use super::Explorer;
use crate::state::Location;
use crate::theme::Palette;
use crate::ui::{file_icon, icon};

const QUICK_LIMIT: usize = 200;
const VISIBLE_ROWS: usize = 8;
const ROW_H: f32 = 40.;

pub(super) struct QuickSearch {
    pub query: String,
    pub results: Vec<Entry>,
    pub selected: usize,
    pub running: bool,
    pub truncated: bool,
    pub root: PathBuf,
    id: u64,
    handle: Option<SearchHandle>,
}

impl Explorer {
    /// Registers the system-wide hotkey. A failure (usually because another
    /// app owns the combination) is kept as a message, never a panic.
    pub(super) fn install_hotkey() -> (Option<GlobalHotKeyManager>, Option<HotKey>, Option<String>)
    {
        if !cfg!(windows) {
            return (None, None, Some("Global hotkeys need Windows.".to_owned()));
        }
        let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space);
        match GlobalHotKeyManager::new() {
            Ok(manager) => match manager.register(hotkey) {
                Ok(()) => (Some(manager), Some(hotkey), None),
                Err(err) => (None, None, Some(format!("Ctrl+Alt+Space is already taken ({err})."))),
            },
            Err(err) => (None, None, Some(format!("Global hotkey unavailable ({err})."))),
        }
    }

    /// Starts the background listener once. It only consumes the global-hotkey
    /// channel; all UI work happens through `this.update`.
    pub(super) fn watch_hotkey(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.window_handle = Some(window.window_handle());
        if self.hotkey_watch {
            return;
        }
        self.hotkey_watch = true;
        let Some(expected) = self.hotkey.map(|hotkey| hotkey.id()) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(70)).await;
                let mut pressed = false;
                while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
                    if event.state == HotKeyState::Pressed && expected == event.id {
                        pressed = true;
                    }
                }
                if !pressed {
                    if this.read_with(cx, |_, _| ()).is_err() {
                        break;
                    }
                    continue;
                }
                let Ok((focus, handle)) =
                    this.read_with(cx, |this, _| (this.focus.clone(), this.window_handle))
                else {
                    break;
                };
                if let Some(handle) = handle {
                    let _ = handle.update(cx, |_root, window, cx| {
                        window.activate_window();
                        cx.activate(true);
                        window.focus(&focus);
                    });
                }
                if this.update(cx, Explorer::open_quick_search).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn open_quick_search(&mut self, cx: &mut Context<Self>) {
        self.open_menu = None;
        self.context_menu = None;
        if self.quick_search.is_some() {
            self.close_quick_search(cx);
            return;
        }
        if self.input.is_some() {
            self.cancel_input(cx);
        }
        let root = match &self.state.location {
            Location::Folder(path) => path.clone(),
            Location::ThisPc => dirs::home_dir().unwrap_or_else(std::env::temp_dir),
        };
        self.quick_search = Some(QuickSearch {
            query: String::new(),
            results: Vec::new(),
            selected: 0,
            running: false,
            truncated: false,
            root,
            id: 0,
            handle: None,
        });
        cx.notify();
    }

    pub(super) fn close_quick_search(&mut self, cx: &mut Context<Self>) {
        if let Some(quick) = self.quick_search.take() {
            if let Some(handle) = quick.handle {
                handle.cancel();
            }
            cx.notify();
        }
    }

    fn run_quick_search(&mut self, cx: &mut Context<Self>) {
        let Some(quick) = &mut self.quick_search else {
            return;
        };
        if let Some(handle) = quick.handle.take() {
            handle.cancel();
        }
        quick.results.clear();
        quick.selected = 0;
        quick.truncated = false;
        let query = Query::parse(&quick.query);
        if query.is_empty() {
            quick.running = false;
            cx.notify();
            return;
        }
        quick.id += 1;
        let id = quick.id;
        quick.running = true;
        let handle = vexlore_search::start(SearchRequest {
            root: quick.root.clone(),
            query,
            include_hidden: self.state.show_hidden,
            tags: Arc::clone(&self.tags),
            limit: QUICK_LIMIT,
        });
        quick.handle = Some(handle);
        Self::poll_quick(id, cx);
        cx.notify();
    }

    fn poll_quick(id: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(30)).await;
                let keep = this.update(cx, |this, cx| this.drain_quick(id, cx)).unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    fn drain_quick(&mut self, id: u64, cx: &mut Context<Self>) -> bool {
        let Some(quick) = &mut self.quick_search else {
            return false;
        };
        if quick.id != id {
            return false;
        }
        let Some(handle) = &quick.handle else {
            return false;
        };
        let mut changed = false;
        let mut finished = false;
        loop {
            match handle.events.try_recv() {
                Ok(SearchEvent::Batch(batch)) => {
                    quick.results.extend(batch);
                    changed = true;
                }
                Ok(SearchEvent::Finished { truncated, .. }) => {
                    quick.truncated = truncated;
                    finished = true;
                    break;
                }
                Ok(SearchEvent::Failed(message)) => {
                    tracing::warn!(error = %message, "quick search failed");
                    finished = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        if finished {
            quick.running = false;
            quick.handle = None;
        }
        if changed || finished {
            cx.notify();
        }
        !finished
    }

    /// Keyboard handling while the overlay is open. Returns `true` if the key
    /// was consumed.
    pub(super) fn quick_key(
        &mut self,
        key: &str,
        ctrl: bool,
        alt: bool,
        typed: Option<&str>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.quick_search.is_none() {
            return false;
        }
        match key {
            "escape" => {
                self.close_quick_search(cx);
                true
            }
            "enter" => {
                self.activate_quick(cx);
                true
            }
            "up" => {
                if let Some(quick) = &mut self.quick_search
                    && !quick.results.is_empty()
                {
                    quick.selected = if quick.selected == 0 {
                        quick.results.len() - 1
                    } else {
                        quick.selected - 1
                    };
                }
                cx.notify();
                true
            }
            "down" => {
                if let Some(quick) = &mut self.quick_search
                    && !quick.results.is_empty()
                {
                    quick.selected = (quick.selected + 1) % quick.results.len();
                }
                cx.notify();
                true
            }
            "backspace" => {
                let empty = if let Some(quick) = &mut self.quick_search {
                    quick.query.pop();
                    quick.query.is_empty()
                } else {
                    false
                };
                if empty {
                    self.clear_quick_results(cx);
                } else {
                    self.run_quick_search(cx);
                }
                true
            }
            _ => {
                if ctrl || alt {
                    return false;
                }
                if let Some(text) = typed {
                    if let Some(quick) = &mut self.quick_search {
                        quick.query.push_str(text);
                    }
                    self.run_quick_search(cx);
                    true
                } else {
                    true
                }
            }
        }
    }

    fn clear_quick_results(&mut self, cx: &mut Context<Self>) {
        if let Some(quick) = &mut self.quick_search {
            if let Some(handle) = quick.handle.take() {
                handle.cancel();
            }
            quick.results.clear();
            quick.running = false;
            quick.selected = 0;
            cx.notify();
        }
    }

    fn activate_quick(&mut self, cx: &mut Context<Self>) {
        let Some(quick) = &self.quick_search else {
            return;
        };
        let Some(entry) = quick.results.get(quick.selected).cloned() else {
            return;
        };
        self.close_quick_search(cx);
        if entry.is_dir() {
            self.navigate(Location::Folder(entry.path), true, cx);
        } else if let Some(parent) = entry.path.parent() {
            self.pending_select = Some(entry.path.clone());
            self.pending_scroll = true;
            self.navigate(Location::Folder(parent.to_path_buf()), true, cx);
        }
    }

    pub(super) fn render_quick_search(
        &self,
        p: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let quick = self.quick_search.as_ref()?;
        let viewport = window.viewport_size();
        let width = (f32::from(viewport.width) - 80.).clamp(420., 720.);
        let start = if quick.results.len() > VISIBLE_ROWS {
            (quick.selected + 1).saturating_sub(VISIBLE_ROWS)
        } else {
            0
        };
        let end = (start + VISIBLE_ROWS).min(quick.results.len());

        let mut results = div().flex().flex_col().children(
            quick.results[start..end].iter().enumerate().map(|(offset, entry)| {
                let index = start + offset;
                quick_result_row(p, entry, index == quick.selected, index, cx)
            }),
        );
        if quick.query.is_empty() {
            results = results.child(
                div()
                    .px_3()
                    .py_4()
                    .text_sm()
                    .text_color(rgba(p.text_dim))
                    .child("Type to search the current folder and everything below it."),
            );
        } else if quick.results.is_empty() {
            results = results.child(
                div()
                    .px_3()
                    .py_4()
                    .text_sm()
                    .text_color(rgba(p.text_dim))
                    .child(if quick.running { "Searching…" } else { "No matching files." }),
            );
        }

        let count = if quick.results.is_empty() {
            String::new()
        } else {
            format!("{}{} result(s)", quick.results.len(), if quick.truncated { "+" } else { "" })
        };
        let root = quick
            .root
            .file_name()
            .map_or_else(|| quick.root.display().to_string(), |n| n.to_string_lossy().into_owned());

        Some(
            div()
                .id("quick-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .justify_center()
                .bg(rgba(0x00_00_00_88))
                .occlude()
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.close_quick_search(cx);
                    }),
                )
                .child(
                    div()
                        .id("quick-panel")
                        .mt(px(96.))
                        .w(px(width))
                        .flex()
                        .flex_col()
                        .rounded_xl()
                        .bg(rgba(p.popup))
                        .border_1()
                        .border_color(rgba(p.border))
                        .shadow_lg()
                        .overflow_hidden()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .h(px(54.))
                                .px_4()
                                .border_b_1()
                                .border_color(rgba(p.border))
                                .child(icon("search", p.accent, 18.))
                                .child(
                                    div().flex().flex_1().min_w_0().items_center().text_lg().child(
                                        if quick.query.is_empty() {
                                            div()
                                                .text_color(rgba(p.text_dim))
                                                .child("Search everywhere…")
                                                .into_any_element()
                                        } else {
                                            div()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(format!("{}▏", quick.query))
                                                .into_any_element()
                                        },
                                    ),
                                )
                                .when(quick.running, |d| d.child(icon("refresh-cw", p.accent, 15.)))
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded_md()
                                        .bg(rgba(p.surface_2))
                                        .text_xs()
                                        .text_color(rgba(p.text_dim))
                                        .child("Esc"),
                                ),
                        )
                        .child(results)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .h(px(30.))
                                .px_4()
                                .border_t_1()
                                .border_color(rgba(p.border))
                                .text_xs()
                                .text_color(rgba(p.text_dim))
                                .child(format!("in {root}"))
                                .child(div().flex_1())
                                .child(count)
                                .child("·")
                                .child("↑↓ choose")
                                .child("·")
                                .child("Enter open"),
                        ),
                )
                .into_any_element(),
        )
    }
}

fn quick_result_row(
    p: Palette,
    entry: &Entry,
    selected: bool,
    index: usize,
    cx: &mut Context<Explorer>,
) -> AnyElement {
    let parent = entry.path.parent().map(|path| path.display().to_string()).unwrap_or_default();
    div()
        .id(("quick-row", index))
        .flex()
        .items_center()
        .gap_3()
        .h(px(ROW_H))
        .px_4()
        .cursor_pointer()
        .when(selected, |d| d.bg(rgba(p.selected)))
        .hover(|s| s.bg(rgba(p.hover)))
        .child(file_icon(entry, p, 0.95))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(div().overflow_hidden().whitespace_nowrap().child(entry.name.clone()))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgba(p.text_dim))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(parent),
                ),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(quick) = &mut this.quick_search {
                quick.selected = index;
            }
            this.activate_quick(cx);
        }))
        .into_any_element()
}
