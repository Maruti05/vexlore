# Architecture

Vexlore follows the layered design in the PRD (§6): a pure domain core, adapters for the
filesystem and background search, and a thin UI on top. Dependencies point inward:
the UI depends on the adapters and the core, and the core depends on nothing project-specific.

```
┌────────────────────────────── crates/app (vexlore.exe) ──────────────────────────────┐
│  main.rs      launch, window options, fatal-error dialog                           │
│  explorer/    GPUI view: mod.rs (state, keys, actions), content.rs (list,       │
│               rows, tiles), chrome.rs (toolbars, menus, sidebar, status)         │
│  state.rs     view-model: history, listing generation, selection, banner           │
│  ui.rs theme.rs assets.rs   widgets, design tokens, embedded SVG icons             │
│  settings.rs  TOML settings (safe defaults)    diagnostics.rs  logs + crash reports│
└─────────────┬───────────────────────────────────────────┬────────────────────────────┘
              │ calls (blocking, run on background)       │ types
┌─────────────▼─────────────────────┐   ┌─────────────────▼──────────────────┐
│ crates/fs  (adapter)              │   │ crates/search  (adapter)           │
│  listing: list_dir, list_drives   │◄──│  start(): thread + channel,        │
│  ops: create, rename, copy, move, │   │  cancel flag, catch_unwind         │
│       move_to_trash               │   │  uses fs::build_entry + Query      │
│  places: quick_access             │   └────────────────────────────────────┘
│  shell: open, reveal, terminal    │
└─────────────┬─────────────────────┘
              │ types
┌─────────────▼──────────────────────────────────────────────────────────────────────┐
│ crates/core  (pure domain, no I/O, no UI)                                          │
│  entry (Entry, EntryKind) · sort (SortSpec, natural_cmp) · query (Query parser)    │
│  name (Windows name rules) · filetype (logos/badges) · group (group-by)            │
│  error (UserError, describe_io_error) · format (sizes)                             │
└────────────────────────────────────────────────────────────────────────────────────┘
```

## Crates

| Crate | Responsibility | Depends on | UI-free |
|-------|----------------|------------|---------|
| `vexlore-core` | Domain rules and messages | serde, chrono, thiserror | yes |
| `vexlore-fs` | Disk access and Windows shell | core, dirs, trash | yes |
| `vexlore-search` | Background walk and matching | core, fs, walkdir | yes |
| `vexlore` (app) | GPUI window, views, settings, logs | everything, gpui | no |

Why this split: the rules that users notice most (sorting, query matching, name validation,
history, and error wording) are covered by fast unit tests that never open a window.

## Key flows

### Opening a folder

1. `Explorer::navigate(Location::Folder(p), record_history, cx)` cancels any search and calls
   `ExplorerState::begin_navigation`, which bumps the **generation** and clears the rows.
2. A background task runs `load_location` → `vexlore_fs::list_dir`.
3. The result returns to the UI through `this.update(...)` → `finish_load`.
   `apply_listing` drops results whose generation is old, so a slow folder can never
   overwrite the one the user is looking at now.
4. The view re-renders. `uniform_list` draws only the visible rows.

### Searching

1. Each keystroke in the search box calls `run_search`: it cancels the previous search
   (`SearchHandle::cancel`), parses the query and starts `vexlore_search::start`.
2. The worker thread walks the tree with `walkdir`, applies `Query::matches` to each entry,
   and sends batches of 128 matches over an `mpsc` channel.
3. A UI task polls the channel every 30 ms (`drain_search`) and appends batches to
   `search_results`. It stops when the search finishes, is cancelled, or is replaced.
4. Result rows are highlighted and show their parent folder.

### File operations

1. A user action (key or click) calls a method such as `delete_selected`. Delete first sets
   `confirm_delete`, which draws the modal; the actual work starts only from
   `confirm_delete`.
2. `Explorer::run_op` moves the blocking work to the background executor.
3. On success, the `done` closure updates state (for example, selects a new folder and starts rename).
4. On failure, `report_op` converts the `OpError` to a `UserError` for the banner.
5. Either way the listing is refreshed, so the UI always shows what is on disk.

The Recycle Bin is reached through COM. GPUI's worker threads may already be in a
multi-threaded apartment, so `trash` is configured with `coinit_multithreaded` rather than its
default single-threaded mode; otherwise `CoInitializeEx` fails with `RPC_E_CHANGED_MODE` and
panics. File-type logos live under `crates/app/assets/icons/brand/` and are compiled in with
`include_bytes!`, then drawn through `img()` (not `svg()`), which preserves their colours.

### Devices

A 3-second timer task re-runs `vexlore_fs::list_drives` on the background executor. When the
set of drive paths changes, `sync_drives` updates the sidebar and, if the user is on **This
PC**, replaces the visible rows in place. Selection is cleared only when the set actually
changes, so idle polls never disturb the view.

### Context menu

`explorer/context.rs` keeps a `ContextMenu { x, y, target, submenu, pinned }` on the view.
Right-clicking a row calls `open_context_menu(Some(index), ...)`; right-clicking empty space
passes `None`. Clicking an unselected row selects it first, but right-clicking inside an
existing multi-selection leaves the selection alone, matching Explorer.

The menu is drawn in-app rather than through `IContextMenu` (the raw COM interface needs
`unsafe`, which the workspace forbids). Every item maps to a real action:

- Open with → `rundll32.exe shell32.dll,OpenAs_RunDLL`.
- Share / Properties → a hidden PowerShell process calls the shell verb through
  `Shell.Application`; the path and verb travel in environment variables so a file name can
  never become command text.
- Compress to ZIP → `vexlore_fs::archive::compress_to_zip` (the `zip` crate).
- Pin → a persisted `Vec<PathBuf>` rendered as the sidebar's **Pinned** section.
- Send to → `ops::copy_into` into Desktop or Documents.

The panel is positioned at the pointer, then clamped against the window so it never runs off
the bottom; secondary rows live in a submenu. Escape and a left click elsewhere close it.

### Quick search overlay

`explorer/quick.rs` registers the system-wide hotkey with `global-hotkey` from the main
thread (the same thread that pumps Win32 messages). A background task polls
`GlobalHotKeyEvent::receiver()`; on a press it activates the window and calls
`open_quick_search`.

The overlay is the same streaming search used by the main search box: each keystroke
cancels the previous `SearchHandle`, parses the query and starts a new walk rooted at the
current folder (or the home folder on This PC). Results arrive in batches and are drawn as
a centred panel with arrow-key selection; Enter navigates to the parent folder and selects
the match. If registration fails, the status bar explains why and the in-app Ctrl + Space
shortcut still works.

### Terminal pane

`explorer/terminal.rs` owns an optional `Terminal`: a `portable-pty` ConPTY session, a
reader thread that forwards bytes over an `mpsc` channel, and a `vt100::Parser`. A UI task
polls every 33 ms, feeds bytes to the parser and resizes the PTY when the pane changes size.
Rendering walks the parsed screen and groups adjacent cells with the same colours into
runs, so ANSI output (including PowerShell, CMD and Git Bash prompts) is drawn as coloured
text.

One ConPTY detail matters: `cmd.exe` and PowerShell send `ESC[6n` (a cursor-position
report) and wait for an answer before drawing their prompt. `Terminal::answer_cursor_query`
replies with `ESC[row;colR`; without it the pane would stay black. The shell choices are
PowerShell, CMD, WSL and Git Bash; the last choice is persisted.

### Checksums and verify copy

Hashing lives in `vexlore-fs/src/hash.rs`: `hash_file` streams the file once through both
SHA-256 and MD5 and returns a `Checksums` value. The dialog opens immediately and hashes on
the background executor, so a slow disk never blocks the UI.

The clipboard remembers the source/destination pairs from the last Vexlore paste. **Verify
last copy** hashes both sides with SHA-256 and reports Match, Mismatch or Failed per file.

### Views, sorting and grouping

1. `ExplorerState::rows()` returns the filtered listing. `arrange` in `vexlore-core::group`
   sorts it and, when grouping is on, splits it into headed sections.
2. `explorer::content::Layout` turns that into virtualised lines: one line per row in
   Details and List, or one line per run of cells in the icon and tile views. `Line::Items`
   stores a range, so a line is cheap to describe and only visible lines are drawn.
3. `ViewMode` supplies the line height, cell size and icon scale. `columns_for` decides how
   many cells fit the current width.
4. The layout is cached by a `LayoutKey` (location, generation, sort, group, view, width), so
   scrolling and selection changes do not rebuild it.

### Glass and responsive layout

Glass starts at the platform window. `main.rs` creates the window with a transparent
background; on the first render `explorer::mod` calls `window_vibrancy::apply_acrylic`,
which uses the Windows 11 DWM system backdrop (`DWMSBT_TRANSIENTWINDOW`, build 22621+) and
falls back to the legacy accent on older Windows. The crate is a safe wrapper: the
workspace still forbids `unsafe` in our own code. If acrylic cannot be applied, Vexlore
logs a warning and falls back to GPUI's legacy blur.

Everything drawn inside is composited over that blur. The palette in `theme.rs` stores
`0xRRGGBBAA` values and call sites use `gpui::rgba`; translucent panel colours, thin light
borders and `shadow_*` utilities produce the glass layers. Toolbars, the sidebar and the
file area are rounded floating panels separated by a small gutter. Popups (menus, dialogs,
quick search, tooltips) use a denser `popup` colour so text stays readable even when the
backdrop is busy. `gpui::linear_gradient` supplies the tinted backdrop wash.

Glass is user-configurable. `Settings { glass, glass_opacity }` is mirrored on the view;
`Palette::glass` multiplies the alpha of backgrounds, borders and tints by the frost
strength, or makes every panel fully opaque when acrylic is switched off. The settings page
flips the DWM backdrop and persists the choice on change.

Responsive sizes are derived from the window viewport and eased with the same tween that
animates the sidebar:

1. `render` records `viewport_w`.
2. `watch_bounds` registers `cx.observe_window_bounds` once. On a real size change it
   computes `search_width_for(width)` (≈26% of the window, clamped to 190–380 px) and
   `expanded_sidebar_width(width)` (≈19%, clamped to 196–260 px), then `animate_layout`
   tweens both values. Sidebar toggles use 260 ms and resizes use 120 ms, both with
   smoothstep easing; a newer change cancels the old tween through a generation counter.
3. Below 760 px the sidebar auto-collapses to its icon rail. The toggle button opens it as
   a temporary drawer and the next breakpoint crossing resets that override.
4. `fit_columns` keeps the Details table honest: Name absorbs slack first; below 720 px of
   file area Type and Size are hidden; below 470 px only Name remains. The header and rows
   share the same fitted values, so they always line up.

### Drive storage

`vexlore_fs::space::drive_spaces` asks `sysinfo` for mounted volumes and returns
`DriveSpace { total, free }` keyed by drive letter. The device poll that already refreshes
the drive list every three seconds also refreshes these values on the background executor;
`sync_spaces` compares the map and only notifies when a number changed. The sidebar draws
a 3 px rounded bar under each drive, with the used percentage beside the name and a tooltip
showing exact free/total sizes. The bar is blue normally, amber above 80% and red above
92%, matching Explorer's warning behaviour.

### Tags and smart folders

`vexlore-core::tags` defines `ColorLabel`, `TagInfo` and `TagIndex` (a path-keyed
`BTreeMap`). The app loads it from `%APPDATA%\Vexlore\metadata.toml` through
`app::metadata`; changes clone the index behind an `Arc`, persist on a background thread
and notify. Rename/move call `TagIndex::move_subtree`, copy/send-to use
`copy_subtree`, and an undone copy drops the new records. Rows and tiles read the same
`Arc<TagIndex>` to draw the colour dot and `#tag +n` badge. The sidebar's **Colours**
section is derived from `TagIndex::used_colors`; clicking a row runs a `color:` search from
the current folder, with the active colour kept on the view alongside smart folders.

`Query` grew tag/colour/date predicates and category shortcuts. The search worker receives
the `Arc<TagIndex>` inside `SearchRequest` and calls `Query::matches_in`, so `untagged`,
`tag:work` and `color:red` are filtered during the walk instead of post-filtering a capped
result set. Smart folders are `{ name, query, scope }` in settings; the sidebar runs the
query from its scope (or home), reusing the streaming search and marking the active row.

### Undo

`explorer/undo.rs` keeps up to 64 `UndoAction`s in memory: rename, move pairs, copied paths
and deleted `TrashedItem`s. Successful operations record an entry from their `run_op`
completion closure. `Ctrl+Z` pops it and runs the inverse on the background executor;
failures are reported and the entry is pushed back. Delete uses
`vexlore_fs::ops::trash_paths`, which lists the Recycle Bin right after deleting to capture
the platform identifiers, and `restore_trashed` puts the files back at their original
paths. Tag records are moved back or dropped in the same step.

### Settings

`settings::load()` runs once at start. Changes (hidden files, sort, group, view, theme,
column widths, sidebar state, pinned folders and the terminal shell) save through
`persist_settings` on a background thread, using a temporary file and a rename.

## Threading model

| Thread | Work |
|--------|------|
| UI (GPUI main thread) | Rendering, input, state changes. Never blocks on I/O. |
| GPUI background executor | Directory listings, drive probing, file operations, settings writes |
| `vexlore-search` thread (one per search) | Filesystem walk and matching |
| Timer tasks | 30 ms search polling; 3 s drive re-probe; cancelled by dropping the task |

## Errors and resilience

See [ERROR_HANDLING.md](ERROR_HANDLING.md). In short: typed errors in the lower layers,
user-facing messages at the UI boundary, panics caught in background tasks and reported
in the log and crash folder, and no failure path that exits the app.

## Design decisions

- [ADR 0001](adr/0001-gpui-ui-framework.md): GPUI pinned to a crates.io release.
- [ADR 0002](adr/0002-no-unsafe-no-elevation.md): no `unsafe`, no elevation, shell via `explorer.exe`.
- [ADR 0003](adr/0003-pure-rust-storage.md): TOML settings now, `redb` for the index later.

## Extension points (planned)

- **Index**: `vexlore-search` gains an index module (in-memory arena, persisted snapshot)
  behind the same `SearchRequest` and `SearchEvent` types, so the UI does not change.
- **Remote locations**: a `Location` variant for devices, backed by a new adapter crate,
  as described in PRD §6.4.2.
- **Platform code**: a `platform-windows` crate for clipboard CF_HDROP, shell icons and
  thumbnails. It will be the only crate allowed to use `unsafe`.
