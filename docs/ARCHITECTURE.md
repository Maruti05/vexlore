# Architecture

Vexlore follows the layered design in the PRD (§6): a pure domain core, adapters for the
filesystem and background search, and a thin UI on top. Dependencies point inward:
the UI depends on the adapters and the core, and the core depends on nothing project-specific.

```
┌────────────────────────────── crates/app (vexlore.exe) ──────────────────────────────┐
│  main.rs      launch, window options, fatal-error dialog                           │
│  explorer.rs  GPUI view: layout, keyboard, file actions, background task wiring    │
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
│  name (Windows name rules) · error (UserError, describe_io_error) · format (sizes) │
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

1. A user action (key or click) calls a method such as `delete_selected`.
2. `Explorer::run_op` moves the blocking work to the background executor.
3. On success, the `done` closure updates state (for example, selects a new folder and starts rename).
4. On failure, `report_op` converts the `OpError` to a `UserError` for the banner.
5. Either way the listing is refreshed, so the UI always shows what is on disk.

### Settings

`settings::load()` runs once at start. Changes (hidden files, sort) save through
`persist_settings` on a background thread, using a temporary file and a rename.

## Threading model

| Thread | Work |
|--------|------|
| UI (GPUI main thread) | Rendering, input, state changes. Never blocks on I/O. |
| GPUI background executor | Directory listings, drive probing, file operations, settings writes |
| `vexlore-search` thread (one per search) | Filesystem walk and matching |
| Timer tasks | 30 ms search polling; cancelled by dropping the search |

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
