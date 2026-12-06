# Developer Guide

For contributors. Read [ARCHITECTURE.md](ARCHITECTURE.md) first for the big picture,
and [SETUP.md](SETUP.md) to get a working build.

## Daily workflow

```powershell
cargo run -p vexlore                       # run the app
cargo run -p vexlore -- "D:\Projects"      # run and open a folder at startup
cargo test --workspace                    # run all tests
cargo clippy --workspace --all-targets    # lint (warnings are errors in CI)
cargo fmt --all                           # format
```

CI runs `fmt --check`, `clippy`, `test` on Windows, and `cargo deny` on Linux.
A change must pass all of them before it can merge.

## Where to put things

| You want to... | Put it in |
|----------------|-----------|
| Add a rule about sorting, filtering, names, sizes, or the query language | `crates/core` (pure, no I/O) |
| Read or change files on disk | `crates/fs` (blocking functions, return typed errors) |
| Add a long-running scan that streams results | `crates/search` (or a new crate following the same pattern) |
| Change what the user sees or how keys behave | `crates/app/src/explorer/` (view: `mod.rs` state/keys/actions, `content.rs` list, `chrome.rs` toolbars and menus) |
| Change the right-click menu | `crates/app/src/explorer/context.rs` |
| Change the quick-search overlay or global hotkey | `crates/app/src/explorer/quick.rs` |
| Change the terminal pane or shell choices | `crates/app/src/explorer/terminal.rs` + `settings.rs` |
| Change checksum or verify-copy dialogs | `crates/app/src/explorer/dialogs.rs` + `crates/fs/src/hash.rs` |
| Add or change a tag/colour label | `crates/core/src/tags.rs` + `crates/app/src/metadata.rs` + `explorer/tags.rs` |
| Add a smart-folder query operator | `crates/core/src/query.rs` (tests live there too) |
| Add or change undo behaviour | `crates/app/src/explorer/undo.rs` + `crates/fs/src/ops.rs` |
| Change ZIP compression | `crates/fs/src/archive.rs` |
| Change a shell verb (Open with, Share, Properties) | `crates/fs/src/shell.rs` |
| Add a rule about navigation history or selection | `crates/app/src/state.rs` (testable, no GPUI) |
| Add an icon | `crates/app/assets/icons/<name>.svg` + an entry in `crates/app/src/assets.rs` |
| Add a file-type logo | Drop the SVG in `crates/app/assets/icons/brand/`, register `brand/<name>` in `assets.rs`, map extensions/names in `crates/core/src/filetype.rs` |
| Change colours | `crates/app/src/theme.rs` |
| Add a user setting | `crates/app/src/settings.rs` (+ wire it in `explorer/mod.rs`) |
| Add a new error message | `crates/core/src/error.rs` (`describe_io_error`) or the `report_op` function in `explorer/mod.rs` |

## Coding rules

1. **The UI thread never does I/O or long work.** Use `cx.background_executor().spawn(...)`
   for work and `cx.spawn(async move |this, cx| ...)` to apply results. Check the
   generation counter before applying a listing so stale results are dropped.
2. **No `unwrap()` or `expect()` on runtime data.** They are fine in tests and build scripts.
   Use `let ... else` or `match`, and report failures through `UserError`.
3. **`unsafe` is forbidden** (`unsafe_code = "forbid"` in the workspace lints). Windows calls
   go through `std` where possible, or through the `trash` and `winresource` crates. If a future
   feature needs FFI, add a separate `platform-windows` crate with a documented exception,
   as described in the PRD (§5.5).
4. **Keep the pure crates pure.** `vexlore-core` must not depend on GPUI, the filesystem, or
   the clock (except for formatting helpers that take explicit values where practical).
5. **Errors are values.** Library functions return `Result` with a typed error
   (`io::Error`, `OpError`, `NameError`). Convert to `UserError` only at the UI boundary.
6. **Comments explain why, not what.** Public items in `core`, `fs` and `search` have doc comments.
7. **Every bug fix gets a regression test** in the crate where the logic lives.

## Testing strategy

| Level | Where | Example |
|-------|-------|---------|
| Unit | `#[cfg(test)]` modules | `query::tests`, `sort::tests`, `name::tests` |
| Filesystem integration | `tempfile::tempdir()` in `crates/fs` | copy trees, refuse overwrite, move into self |
| Background work | `crates/search` tests with real threads and channels | limit, hidden files |
| View-model | `crates/app/src/state.rs` tests | history, stale results, range selection |
| Manual GUI | Run `cargo run -p vexlore` and follow the checklist below | |

Manual checklist before a release:

- [ ] Open This PC, a drive, a folder with 10k+ files; scrolling stays smooth.
- [ ] Type in search; results stream and Esc clears them.
- [ ] Rename: F2 shows the name selected in place; typing replaces it; Enter commits, Esc cancels.
- [ ] Delete asks first; Cancel/Esc leaves the item, Delete/Enter sends it to the Recycle Bin.
- [ ] Plug in a USB stick; it appears in This PC within a few seconds without a restart.
- [ ] Open a folder that needs admin rights; a friendly "Access denied" banner appears and
      the app keeps working.
- [ ] Eject a USB drive while it is open; the app stays up and shows a message.
- [ ] Hidden-file toggle (Ctrl+H) persists after restart.
- [ ] Settings file is created in `%APPDATA%\Vexlore\settings.toml`.

## Adding a feature (checklist)

1. Write the rule in `core` or `state` with tests first.
2. Add the I/O in `fs` or `search`, returning typed errors.
3. Wire the UI in `explorer/`: a key binding in `on_key` (`mod.rs`), and a menu item or button in the render methods (`chrome.rs`).
4. Make sure it works from the keyboard alone.
5. Update [USER_GUIDE.md](USER_GUIDE.md) and [CHANGELOG.md](../CHANGELOG.md).
6. Run `cargo fmt`, `cargo clippy`, `cargo test`.

## Working with GPUI

- GPUI is pinned to `=0.2.2` in the workspace `Cargo.toml`. Upgrades are deliberate, see
  [ADR 0001](adr/0001-gpui-ui-framework.md).
- Read the real API in the cargo registry after `cargo fetch`:
  `%USERPROFILE%\.cargo\registry\src\index.crates.io-*\gpui-0.2.2\src`.
- Common patterns used in this code base:
  - `cx.listener(|this, event: &ClickEvent, window, cx| ...)` for click and key handlers.
  - `uniform_list(id, count, move |range, window, cx| ...)` for virtualised rows. The closure
    is `'static`, so pass cheap clones (e.g. `Arc<Vec<Entry>>`) and an `Entity` for callbacks.
  - `svg().path("icons/x.svg")` for monochrome UI icons, coloured by `text_color`.
  - `img("icons/brand/x.svg")` for full-colour file-type logos. `img` rasterises the SVG
    with `resvg` and keeps its fills; `svg()` would flatten everything to one colour.
  - `window.focus(&handle)` to route keyboard input to the root view.
  - `WindowBackgroundAppearance::Blurred` for the acrylic window, and `rgba(0xRRGGBBAA)`
    for translucent glass. Palette colours already include alpha; do not wrap them with
    `rgb()` (that drops the alpha byte and shifts the channels).
  - `cx.observe_window_bounds(window, ...)` for resize work. Store the returned
    `Subscription` on the view or it unsubscribes immediately. `animate_layout` tweens the
    search/sidebar widths; keep side effects out of `render` (the observer is the hook).
  - `shadow_sm`/`shadow_lg` and `linear_gradient` come from the GPUI prelude and keep the
    glass panels readable without custom shaders.
  - Acrylic uses `window_vibrancy::apply_acrylic(&window, None)` on the Windows 11 DWM
    backdrop, with a legacy fallback. `window` implements `HasWindowHandle`, so no raw
    handle or `unsafe` is needed. Clear it with `clear_acrylic` when glass is disabled.
  - Drive capacity comes from `sysinfo` through `vexlore_fs::drive_spaces`; it runs on the
    background executor with the drive poll.
- Global hotkeys use `global-hotkey`. Create `GlobalHotKeyManager::new()` on the main thread
  and keep the manager alive on the view; dropping it unregisters the hotkey. Poll
  `GlobalHotKeyEvent::receiver().try_recv()` from a background task instead of blocking.
- The terminal uses `portable-pty` (ConPTY) and `vt100`. ConPTY asks for a cursor position
  with `ESC[6n` on startup; reply with `ESC[row;colR` or shells such as PowerShell wait
  forever before drawing a prompt. `Terminal::answer_cursor_query` does this.
- `Find` a menu item by element id in tests? GPUI has no widget tree access here, so test
  the pure helpers (`Query`, `hash`, `archive`) and smoke-test the window manually.

## Debugging

- Logs: `%LOCALAPPDATA%\Vexlore\logs\vexlore.log.<date>`. The log level is `info`; change `with_max_level` in `crates/app/src/diagnostics.rs` for more detail.
- Crash reports: `%LOCALAPPDATA%\Vexlore\crashes\`.
- Attach a debugger to `target\debug\vexlore.exe` (Visual Studio or VS Code with CodeLLDB).
- The release profile keeps line tables (`debug = "line-tables-only"`) so crash backtraces
  point at source lines.

## Commit and PR conventions

- Use Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`).
- One logical change per PR. Describe the user-visible effect and how you tested it.
