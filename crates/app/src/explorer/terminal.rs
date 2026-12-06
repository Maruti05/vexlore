//! The embedded terminal pane.
//!
//! A `ConPTY` session is driven by `portable-pty`; output is parsed by `vt100`
//! and drawn as coloured text runs. Reading happens on a dedicated thread so a
//! chatty shell can never stall the UI. The pane starts in the folder that is
//! currently open in the file list.

use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, div, px, rgb, rgba,
};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use vt100::{Color, Parser};

use super::Explorer;
use crate::settings::ShellKind;
use crate::state::Location;
use crate::theme::Palette;
use crate::ui::{icon, icon_button};

const LINE_H: f32 = 17.;
const FONT_SIZE: f32 = 13.;
const CHAR_W: f32 = 7.85;
const PAD_X: f32 = 10.;
const HEADER_H: f32 = 34.;
const SCROLLBACK: usize = 2_000;

const FG: u32 = 0xd8_de_e9;
const BG: u32 = 0x12_14_1a;
const CURSOR: u32 = 0x7c_9c_ff;
const ANSI: [u32; 16] = [
    0x1c_1f_26, 0xe0_6c_75, 0x98_c3_79, 0xe5_c0_7b, 0x61_af_ef, 0xc6_78_dd, 0x56_b6_c2, 0xab_b2_bf,
    0x5c_63_70, 0xeb_71_7b, 0xa8_d3_89, 0xec_c8_8b, 0x71_bf_ff, 0xd6_88_ed, 0x66_c7_d3, 0xff_ff_ff,
];

/// A live shell session plus its parsed screen.
pub(super) struct Terminal {
    pub shell: ShellKind,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    output: Receiver<Vec<u8>>,
    parser: Parser,
    rows: u16,
    cols: u16,
    pub exited: bool,
    pub started_in: PathBuf,
}

impl Terminal {
    /// Starts `shell` inside `dir`. Returns a calm error message on failure.
    pub fn spawn(dir: &Path, shell: ShellKind, rows: u16, cols: u16) -> Result<Self, String> {
        let rows = rows.max(2);
        let cols = cols.max(20);
        let pty = native_pty_system();
        let pair = pty
            .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
            .map_err(|err| format!("Could not create a terminal: {err}"))?;
        let mut command = command_for(shell, dir)?;
        command.env("TERM", "xterm-256color");
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|err| format!("Could not start {}: {err}", shell.label()))?;
        drop(pair.slave);
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| format!("Could not read from the terminal: {err}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|err| format!("Could not write to the terminal: {err}"))?;
        let (sender, output) = mpsc::channel();
        std::thread::Builder::new()
            .name("vexlore-terminal".to_owned())
            .spawn(move || {
                let mut buffer = [0_u8; 8192];
                loop {
                    match reader.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(read) => {
                            if sender.send(buffer[..read].to_vec()).is_err() {
                                break;
                            }
                        }
                    }
                }
            })
            .map_err(|err| format!("Could not start the terminal reader: {err}"))?;

        Ok(Self {
            shell,
            master: pair.master,
            writer,
            child,
            output,
            parser: Parser::new(nonzero(rows), nonzero(cols), SCROLLBACK),
            rows,
            cols,
            exited: false,
            started_in: dir.to_path_buf(),
        })
    }

    /// Feeds buffered output to the parser. Returns `true` when anything changed.
    pub fn drain(&mut self) -> bool {
        let mut changed = false;
        loop {
            match self.output.try_recv() {
                Ok(bytes) => {
                    self.parser.process(&bytes);
                    self.answer_cursor_query(&bytes);
                    changed = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.exited = true;
                    changed = true;
                    break;
                }
            }
        }
        if !self.exited {
            if let Ok(Some(_)) = self.child.try_wait() {
                self.exited = true;
                changed = true;
            }
        }
        changed
    }

    /// Answers the cursor-position report (`ESC[6n`) that `cmd.exe` and
    /// PowerShell send on startup. Without a reply they wait forever before
    /// drawing their first prompt.
    fn answer_cursor_query(&mut self, bytes: &[u8]) {
        if !bytes.windows(4).any(|window| window == b"\x1b[6n") {
            return;
        }
        let (row, col) = {
            let screen = self.parser.screen();
            screen.cursor_position()
        };
        let reply = format!("\x1b[{};{}R", row.saturating_add(1), col.saturating_add(1));
        if self.writer.write_all(reply.as_bytes()).is_ok() {
            let _ = self.writer.flush();
        }
    }

    /// Resizes both the `ConPTY` and the screen model.
    pub fn resize(&mut self, rows: u16, cols: u16) {
        let rows = rows.max(2);
        let cols = cols.max(20);
        if rows == self.rows && cols == self.cols {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        self.parser.set_size(nonzero(rows), nonzero(cols));
        let _ = self.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
    }

    pub fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.writer.write_all(bytes)?;
        self.writer.flush()
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn nonzero(value: u16) -> NonZeroU16 {
    NonZeroU16::new(value.max(1)).unwrap_or(NonZeroU16::MIN)
}

fn command_for(shell: ShellKind, dir: &Path) -> Result<CommandBuilder, String> {
    let mut command = match shell {
        ShellKind::PowerShell => {
            let mut command = CommandBuilder::new("powershell.exe");
            command.args(["-NoLogo", "-NoExit"]);
            command
        }
        ShellKind::Cmd => CommandBuilder::new("cmd.exe"),
        ShellKind::Wsl => {
            let mut command = CommandBuilder::new("wsl.exe");
            let dir_text = dir.to_string_lossy();
            command.args(["--cd", dir_text.as_ref()]);
            command
        }
        ShellKind::GitBash => {
            let path = git_bash().ok_or_else(|| {
                "Git Bash was not found. Install Git for Windows or choose another shell."
                    .to_owned()
            })?;
            let mut command = CommandBuilder::new(path);
            command.args(["--login", "-i"]);
            command
        }
    };
    if shell != ShellKind::Wsl {
        command.cwd(dir);
    }
    Ok(command)
}

fn git_bash() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        candidates.push(PathBuf::from(program_files).join("Git").join("bin").join("bash.exe"));
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles(x86)") {
        candidates.push(PathBuf::from(program_files).join("Git").join("bin").join("bash.exe"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates
            .push(PathBuf::from(local).join("Programs").join("Git").join("bin").join("bash.exe"));
    }
    candidates.into_iter().find(|path| path.is_file())
}

impl Explorer {
    pub(super) fn toggle_terminal(&mut self, cx: &mut Context<Self>) {
        if self.terminal.is_some() {
            self.terminal = None;
            self.terminal_focused = false;
            self.terminal_gen = self.terminal_gen.wrapping_add(1);
            cx.notify();
            return;
        }
        self.open_terminal(cx);
    }

    fn open_terminal(&mut self, cx: &mut Context<Self>) {
        let dir = match &self.state.location {
            Location::Folder(path) => path.clone(),
            Location::ThisPc => dirs::home_dir().unwrap_or_else(std::env::temp_dir),
        };
        let rows = terminal_rows(self.terminal_height);
        let cols = terminal_cols(self.viewport_w);
        match Terminal::spawn(&dir, self.terminal_shell, rows, cols) {
            Ok(terminal) => {
                self.terminal = Some(terminal);
                self.terminal_focused = true;
                self.terminal_gen = self.terminal_gen.wrapping_add(1);
                let generation = self.terminal_gen;
                Self::watch_terminal(generation, cx);
            }
            Err(message) => {
                self.report(vexlore_core::UserError::new(
                    "Terminal could not start",
                    message,
                    vexlore_core::Severity::Warning,
                ));
            }
        }
        cx.notify();
    }

    /// Polls the PTY a few times a second while the pane is open, so output
    /// arrives without a blocking read on the UI thread.
    fn watch_terminal(generation: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(33)).await;
                let keep = this
                    .update(cx, |this, cx| {
                        if this.terminal_gen != generation || this.terminal.is_none() {
                            return false;
                        }
                        this.poll_terminal();
                        let changed = this.terminal.as_mut().is_some_and(Terminal::drain);
                        if changed {
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn set_terminal_shell(&mut self, shell: ShellKind, cx: &mut Context<Self>) {
        if self.terminal_shell == shell && self.terminal.is_some() {
            return;
        }
        self.terminal_shell = shell;
        self.persist_settings(cx);
        if self.terminal.is_some() {
            self.terminal = None;
            self.open_terminal(cx);
        }
        cx.notify();
    }

    pub(super) fn restart_terminal(&mut self, cx: &mut Context<Self>) {
        if self.terminal.is_some() {
            self.terminal = None;
            self.open_terminal(cx);
        }
    }

    /// Drains output and keeps the PTY size in step with the pane. Called from
    /// the render loop, so it never blocks.
    pub(super) fn poll_terminal(&mut self) {
        let rows = terminal_rows(self.terminal_height);
        let cols = terminal_cols(self.viewport_w);
        if let Some(terminal) = &mut self.terminal {
            terminal.resize(rows, cols);
        }
    }

    /// Sends one keystroke to the shell. Returns `false` when there is no pane.
    pub(super) fn send_terminal_key(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(terminal) = &mut self.terminal else {
            return false;
        };
        if terminal.exited {
            return true;
        }
        let keystroke = &event.keystroke;
        let key = keystroke.key.as_str();
        let mods = keystroke.modifiers;
        let bytes: Option<Vec<u8>> = if mods.control {
            ctrl_bytes(key, mods.shift).map(<[u8]>::to_vec)
        } else {
            match key {
                "enter" => Some(b"\r".to_vec()),
                "space" => Some(b" ".to_vec()),
                "tab" if mods.shift => Some(b"\x1b[Z".to_vec()),
                "tab" => Some(b"\t".to_vec()),
                "backspace" => Some(b"\x7f".to_vec()),
                "escape" => Some(b"\x1b".to_vec()),
                "delete" => Some(b"\x1b[3~".to_vec()),
                "insert" => Some(b"\x1b[2~".to_vec()),
                "home" => Some(b"\x1b[H".to_vec()),
                "end" => Some(b"\x1b[F".to_vec()),
                "pageup" => Some(b"\x1b[5~".to_vec()),
                "pagedown" => Some(b"\x1b[6~".to_vec()),
                "up" => Some(cursor_key('A', terminal.parser.screen().application_cursor())),
                "down" => Some(cursor_key('B', terminal.parser.screen().application_cursor())),
                "right" => Some(cursor_key('C', terminal.parser.screen().application_cursor())),
                "left" => Some(cursor_key('D', terminal.parser.screen().application_cursor())),
                _ => keystroke
                    .key_char
                    .as_deref()
                    .filter(|text| !text.is_empty() && !mods.alt)
                    .map(|text| text.as_bytes().to_vec()),
            }
        };
        if let Some(bytes) = bytes {
            if let Err(err) = terminal.write(&bytes) {
                self.status = Some(format!("Terminal write failed: {err}"));
            }
        }
        cx.notify();
        true
    }

    /// Draws the pane body. The header has the shell picker, restart and close.
    pub(super) fn render_terminal(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(terminal) = &self.terminal else {
            return div().into_any_element();
        };
        let body = Self::render_terminal_screen(terminal);
        let mut header = div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(HEADER_H))
            .px_3()
            .flex_none()
            .bg(rgba(p.surface))
            .border_b_1()
            .border_color(rgba(p.border))
            .child(icon("terminal", p.accent, 15.))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(p.text))
                    .child("Terminal"),
            )
            .child(
                div()
                    .text_xs()
                    .max_w(px(360.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_color(rgba(p.text_dim))
                    .child(terminal.started_in.display().to_string()),
            )
            .child(div().flex_1());
        for shell in ShellKind::ALL {
            let active = shell == terminal.shell;
            header = header.child(
                div()
                    .id(("shell", shell as usize))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_xs()
                    .cursor_pointer()
                    .when(active, |d| d.bg(rgba(p.selected)).text_color(rgba(p.accent)))
                    .when(!active, |d| {
                        d.text_color(rgba(p.text_muted)).hover(|s| s.bg(rgba(p.hover)))
                    })
                    .child(shell.short_label())
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.set_terminal_shell(shell, cx)),
                    ),
            );
        }
        if terminal.exited {
            header = header
                .child(div().px_2().text_xs().text_color(rgba(p.warning)).child("process ended"));
        }
        header = header
            .child(icon_button(
                p,
                "terminal-restart",
                "refresh-cw",
                "Restart shell",
                true,
                cx.listener(|this, _, _, cx| this.restart_terminal(cx)),
            ))
            .child(icon_button(
                p,
                "terminal-close",
                "x",
                "Close terminal pane",
                true,
                cx.listener(|this, _, _, cx| this.toggle_terminal(cx)),
            ));
        div()
            .id("terminal-pane")
            .flex()
            .flex_col()
            .flex_none()
            .h(px(self.terminal_height))
            .w_full()
            .rounded_xl()
            .border_1()
            .border_color(rgba(p.border))
            .shadow_lg()
            .overflow_hidden()
            .bg(rgba(0x12_14_1a_ee))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus);
                    this.terminal_focused = true;
                    cx.notify();
                }),
            )
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(header)
            .child(body)
            .into_any_element()
    }

    fn render_terminal_screen(terminal: &Terminal) -> AnyElement {
        let screen = terminal.parser.screen();
        let cursor = screen.cursor_position();
        let show_cursor = !terminal.exited;
        let rows = terminal.rows;
        let cols = terminal.cols;
        let mut body = div()
            .id("terminal-screen")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .px(px(PAD_X))
            .py_1()
            .font_family("Consolas")
            .text_size(px(FONT_SIZE))
            .text_color(rgb(FG));
        for row in 0..rows {
            let mut spans: Vec<Span> = Vec::new();
            for col in 0..cols {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let mut foreground = color_of(cell.fgcolor(), FG);
                let mut background = match cell.bgcolor() {
                    Color::Default => None,
                    other => Some(color_of(other, BG)),
                };
                if cell.inverse() {
                    let inverted = background.unwrap_or(FG);
                    background = Some(foreground);
                    foreground = inverted;
                }
                if show_cursor && row == cursor.0 && col == cursor.1 {
                    background = Some(CURSOR);
                    foreground = BG;
                }
                let text = if cell.contents().is_empty() {
                    " ".to_owned()
                } else {
                    cell.contents().to_owned()
                };
                let bold = cell.bold();
                match spans.last_mut() {
                    Some(last)
                        if last.fg == foreground && last.bg == background && last.bold == bold =>
                    {
                        last.text.push_str(&text);
                    }
                    _ => spans.push(Span { text, fg: foreground, bg: background, bold }),
                }
            }
            let mut line = div().flex().flex_none().h(px(LINE_H)).whitespace_nowrap();
            for span in spans {
                let mut element = div()
                    .flex_none()
                    .text_color(rgb(span.fg))
                    .when(span.bold, |d| d.font_weight(FontWeight::BOLD))
                    .child(span.text);
                if let Some(bg) = span.bg {
                    element = element.bg(rgb(bg));
                }
                line = line.child(element);
            }
            body = body.child(line);
        }
        body.into_any_element()
    }
}

struct Span {
    text: String,
    fg: u32,
    bg: Option<u32>,
    bold: bool,
}

fn terminal_rows(height: f32) -> u16 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let usable = (height - HEADER_H - 8.).max(LINE_H * 2.);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rows = (usable / LINE_H).floor().clamp(2., 80.) as u16;
    rows
}

fn terminal_cols(width: f32) -> u16 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let usable = (width - PAD_X * 2. - 16.).max(CHAR_W * 20.);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cols = (usable / CHAR_W).floor().clamp(20., 300.) as u16;
    cols
}

fn cursor_key(letter: char, application: bool) -> Vec<u8> {
    if application {
        format!("\x1bO{letter}").into_bytes()
    } else {
        format!("\x1b[{letter}").into_bytes()
    }
}

fn ctrl_bytes(key: &str, shift: bool) -> Option<&'static [u8]> {
    let bytes: &'static [u8] = match key {
        "a" if shift => b"\x01",
        "a" => b"\x01",
        "b" => b"\x02",
        "c" if shift => b"\x03",
        "c" => b"\x03",
        "d" => b"\x04",
        "e" => b"\x05",
        "f" => b"\x06",
        "g" => b"\x07",
        "h" => b"\x08",
        "k" => b"\x0b",
        "l" => b"\x0c",
        "n" => b"\x0e",
        "p" => b"\x10",
        "r" => b"\x12",
        "u" => b"\x15",
        "v" => b"\x16",
        "w" => b"\x17",
        "x" => b"\x18",
        "z" => b"\x1a",
        _ => return None,
    };
    Some(bytes)
}

fn color_of(color: Color, default: u32) -> u32 {
    match color {
        Color::Default => default,
        Color::Idx(index) => ansi(index),
        Color::Rgb(r, g, b) => (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
    }
}

fn ansi(index: u8) -> u32 {
    match index {
        0..=15 => ANSI[usize::from(index)],
        16..=231 => {
            let value = index - 16;
            let r = cube(value / 36);
            let g = cube((value % 36) / 6);
            let b = cube(value % 6);
            (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
        }
        _ => {
            let level = 8 + (index - 232) * 10;
            (u32::from(level) << 16) | (u32::from(level) << 8) | u32::from(level)
        }
    }
}

fn cube(value: u8) -> u8 {
    if value == 0 { 0 } else { 55 + value * 40 }
}
