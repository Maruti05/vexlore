//! Opening items with the Windows shell. No elevation and no COM is needed.
//!
//! Arguments are always passed as separate process arguments, never through
//! a shell string, so file names cannot inject commands.

use std::io;
use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// Keeps helper consoles (PowerShell) from flashing a black window.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Opens a file with its default application, or a folder in Explorer.
pub fn open_path(path: &Path) -> io::Result<()> {
    Command::new("explorer").arg(path).spawn().map(|_| ())
}

/// Opens Explorer with `path` selected inside its parent folder.
pub fn reveal_in_explorer(path: &Path) -> io::Result<()> {
    let mut select = std::ffi::OsString::from("/select,");
    select.push(path.as_os_str());
    Command::new("explorer").arg(select).spawn().map(|_| ())
}

/// Opens a terminal in `dir`. Prefers Windows Terminal, then falls back to `cmd`.
pub fn open_terminal(dir: &Path) -> io::Result<()> {
    match Command::new("wt").arg("-d").arg(dir).spawn() {
        Ok(_) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Command::new("cmd")
            .args(["/C", "start", "", "cmd.exe"])
            .current_dir(dir)
            .spawn()
            .map(|_| ()),
        Err(err) => Err(err),
    }
}

/// Shows the Windows "Open with" picker for `path`.
///
/// `rundll32` runs the same shell verb Explorer's dialog uses, so the list of
/// installed applications and the "always use this app" checkbox both work.
pub fn open_with(path: &Path) -> io::Result<()> {
    if !cfg!(windows) {
        return Err(io::Error::new(io::ErrorKind::Unsupported, "only available on Windows"));
    }
    let mut command = Command::new("rundll32.exe");
    command.arg("shell32.dll,OpenAs_RunDLL").arg(path);
    hidden(&mut command).spawn().map(|_| ())
}

/// Runs a standard shell verb (`Properties`, `Share`, ...) on `path`.
///
/// The path and verb travel through environment variables, not through the
/// PowerShell source text, so a file name can never become a command.
pub fn invoke_verb(path: &Path, verb: &str) -> io::Result<()> {
    const SCRIPT: &str = r"
$ErrorActionPreference = 'Stop'
$p = $env:VEXLORE_PATH
$parent = Split-Path -LiteralPath $p -Parent
$leaf = Split-Path -LiteralPath $p -Leaf
if ([string]::IsNullOrEmpty($parent) -or [string]::IsNullOrEmpty($leaf)) { exit 2 }
$shell = New-Object -ComObject Shell.Application
$item = $shell.Namespace($parent).ParseName($leaf)
if ($null -eq $item) { exit 2 }
$verb = $env:VEXLORE_VERB
$entry = $item.Verbs() | Where-Object { ($_.Name -replace '&', '') -ieq $verb } | Select-Object -First 1
if ($null -ne $entry) { $entry.DoIt() } else { $item.InvokeVerb($verb) }
";
    if !cfg!(windows) {
        return Err(io::Error::new(io::ErrorKind::Unsupported, "only available on Windows"));
    }
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", SCRIPT])
        .env("VEXLORE_PATH", path)
        .env("VEXLORE_VERB", verb);
    hidden(&mut command).spawn().map(|_| ())
}

#[cfg(windows)]
fn hidden(command: &mut Command) -> &mut Command {
    command.creation_flags(CREATE_NO_WINDOW)
}

#[cfg(not(windows))]
fn hidden(command: &mut Command) -> &mut Command {
    command
}
