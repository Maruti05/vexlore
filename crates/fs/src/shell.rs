//! Opening items with the Windows shell. No elevation and no COM is needed.
//!
//! Arguments are always passed as separate process arguments, never through
//! a shell string, so file names cannot inject commands.

use std::io;
use std::path::Path;
use std::process::Command;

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
