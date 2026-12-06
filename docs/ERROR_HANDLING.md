# Error Handling

Goal: when something goes wrong on Windows, the user sees a short, calm message that says
what happened and what to do next. The app keeps running, the rest of the system is not
affected, and developers get the technical details in the log.

## The layers

| Layer | Error type | Responsibility |
|-------|------------|----------------|
| `core` | `NameError`, `UserError` | Rules and messages that do not need I/O |
| `fs` | `std::io::Error`, `OpError` | Keep the OS error and the path it happened on |
| `search` | `SearchEvent::Failed` | Report an internal failure without ending the app |
| `app` | `UserError` (banner) | Show a message; never a Rust `Debug` string |

Conversion happens at the boundary: `describe_io_error(&err, "Opening folder")` in
`crates/core/src/error.rs` turns an OS error into a title, a detail, and a severity.

## What the user sees

Every failure becomes a banner above the list with:

- **Title**: what failed, e.g. *Opening folder: Access denied*.
- **Detail**: one sentence with the next step.
- **Severity**: colour (amber for warnings, red for errors, blue for information).
- **Dismiss** button.

| Situation | Title | Detail (summary) |
|-----------|-------|------------------|
| Access denied | Access denied | Choose another folder or check permissions. |
| Drive removed or not ready (code 21) | Drive not ready | The drive may be disconnected or ejected. |
| Locked file (code 32/33) | File in use | Close the other program and try again. |
| Not enough space (112) | Not enough space | The destination drive is full. |
| Path too long (206) | Path too long | Move the item closer to the drive root. |
| Name already used | Already exists | Choose another name. |
| Reserved or invalid name (`CON`, `a:b`) | Invalid name | Explains the rule that was broken. |
| Missing folder (typed in address bar) | Item not found | Refresh, or check the path. |
| Slow or offline network share | Location not responding | The share did not answer in time. |
| Recycle Bin unavailable | Recycle Bin unavailable | Nothing was deleted permanently. |
| Anything else | `<Action> failed` | Technical details were saved to the log folder. |

The list keeps showing its last good state. If a folder cannot be opened, the empty state
says so, and the back button still works.

## Specific guarantees

1. **Partial failures stop early and say so.** A multi-item copy or delete stops at the first
   error, reports it, and refreshes the listing so the screen matches the disk.
2. **No overwrites.** `unique_destination` picks `name (2).ext` instead of replacing a file.
3. **Unreadable entries are skipped, not fatal.** `list_dir` logs a warning for one bad item
   and returns the rest of the folder.
4. **Stale results are dropped.** A slow listing for a folder the user has left cannot
   overwrite the current view (generation check).
5. **Deletes are recoverable.** Files go to the Recycle Bin via the `trash` crate. The crate is
   built with `coinit_multithreaded` because GPUI's worker threads may already use an MTA;
   the default STA setting makes `CoInitializeEx` panic with `RPC_E_CHANGED_MODE`.
6. **Settings never block startup.** A corrupt `settings.toml` logs a warning and uses defaults.
   Saves are atomic (write a temp file, then rename).
7. **Search is contained.** The worker runs in `catch_unwind`. A panic becomes
   `SearchEvent::Failed`, which shows a warning and keeps the partial results.
8. **A busy hotkey never blocks the app.** If `global-hotkey` cannot register
   Ctrl + Alt + Space, Vexlore keeps the in-app shortcut and explains the conflict in the
   status bar. Dropping the manager is clean.
9. **A missing shell is a message, not a crash.** WSL without a distribution or Git Bash
   without Git for Windows produces a warning; the pane stays closed and browsing continues.
10. **Checksums and ZIP compression fail inside their dialogs.** A read error or a locked
    destination shows the reason in the dialog or status bar; no partial `name.zip` is left
    behind (`discard_failed_archive`).
11. **The terminal cannot stall the UI.** PTY reads happen on a dedicated thread, the parser
    is fed from a 33 ms poll, and a dead child marks the session as exited instead of
    panicking.
12. **Glass never blocks work.** If the DWM acrylic backdrop is unavailable, Vexlore logs a
    warning, falls back to legacy blur, and everything remains readable. The user can turn
    glass off entirely from Settings, which also makes every panel opaque.
13. **Drive statistics are best-effort.** `sysinfo` runs on the device poll; a volume that
    cannot be queried simply has no usage bar, and the rest of the sidebar keeps working.
14. **Tag metadata never blocks browsing.** A corrupt or unreadable `metadata.toml` logs a
    warning and starts with no tags; saving happens on a background thread and only logs a
    warning on failure.
15. **Undo is retryable.** If an inverse operation fails (locked file, restore collision),
    Vexlore reports why and keeps the entry on the stack; no partial state is hidden. A
    failed copy-undo leaves the copies in place and reports the Recycle Bin error.

## Panics

- `diagnostics::init` installs a panic hook. It logs the panic location and message, captures
  a backtrace, and writes `%LOCALAPPDATA%\Vexlore\crashes\crash-<time>.txt`.
- The release profile uses `panic = "unwind"` (not `abort`), so a panic in a background task
  unwinds only that task. The PRD asks that one failing task never kills the app; this setting
  is what makes that possible.
- Panics on the UI thread are logged and reported the same way. GPUI decides how far a
  UI-thread panic can propagate, so treat any crash report as a bug to fix.
- A panic inside a `thread_local!` initializer cannot unwind and aborts the process. The
  Recycle Bin crate used to do exactly that on the wrong COM apartment; configuration matters.
- Do not use `unwrap()` on runtime data. Use `let ... else` or `match`.

## Startup failures

If the window cannot be created, `launch` logs the error, shows a native dialog with the log
folder path, and quits cleanly. The dialog uses `rfd`, which needs no console window.

## Logs

- Location: `%LOCALAPPDATA%\Vexlore\logs\vexlore.log.YYYY-MM-DD` (daily rotation).
- Level: `info` by default. Change `with_max_level` in `crates/app/src/diagnostics.rs` to `DEBUG` or `TRACE` to get more detail.
- The log can contain file paths. Remove it before sharing it publicly.

## Adding a new error

1. Prefer an existing category in `describe_io_error`. Add a Windows code or `ErrorKind`
   mapping only when it gives the user a different action.
2. Write the title as "What failed" and the detail as "What to do". Avoid jargon and error codes.
3. Add a unit test in `crates/core/src/error.rs`.
4. Log the technical detail with `tracing::warn!` or `error!`, including the path where helpful.
