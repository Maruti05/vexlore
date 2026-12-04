# Project Requirements Document (PRD)

## "Swift" (working name) — A Blazing-Fast, Search-First File Explorer for Windows

| | |
|---|---|
| **Document version** | 1.0 (Draft for review) |
| **Language** | Rust (100%, stable toolchain) |
| **UI framework** | GPUI (GPU-accelerated UI framework from the Zed project) |
| **Target OS (Phase 1)** | Windows 10 (21H2+) and Windows 11, x64 (ARM64 as stretch) |
| **Future target** | Windows ⇄ Android file transfer and remote browsing (Android app in Flutter) |

---

## 1. Purpose and Vision

### 1.1 Problem statement
The built-in Windows File Explorer is slow: folder opening lags on large directories, search is sluggish and unreliable, and the UI is heavy. Users who work with large codebases, media libraries, or big drives lose time every day.

### 1.2 Vision
A native, GPU-rendered file explorer where **every interaction feels instant**. Search is the hero feature: results appear as the user types, across millions of files, with no visible lag. The architecture must also be ready to grow into a cross-device file manager that talks to an Android (Flutter) companion app.

### 1.3 Goals
1. **Speed first**: faster than Windows Explorer in every measurable scenario.
2. **Search-first experience**: instant, as-you-type search across all drives.
3. **Production-grade quality**: clean architecture, tests, CI, signed installer, crash reporting.
4. **Pure-Rust stack**: prefer pure-Rust crates; keep non-Rust code to unavoidable OS calls.
5. **Future-ready**: transfer/sync layer can be added without rewriting the core.

### 1.4 Non-goals (Phase 1)
- No macOS/Linux builds (the architecture keeps this possible, but it is not delivered).
- No cloud storage integration.
- No Android code (only a prepared architecture and protocol design).
- No replacement of the Windows shell (the app runs as a normal application).

---

## 2. Target Users

| Persona | Needs |
|---|---|
| **Developer / power user** | Instant file lookup in huge repos, keyboard-first, regex search, path copying |
| **Creator / media user** | Fast thumbnails for images/videos, large folders, sorting by date/size |
| **General user** | Familiar explorer layout, drag and drop, simple search |
| **Android + Windows user (future)** | Browse phone files from PC, transfer files quickly and safely |

---

## 3. Scope Overview

### 3.1 Phase roadmap

| Phase | Name | Outcome |
|---|---|---|
| **P0** | Foundation | Workspace, CI, GPUI shell window, FS abstraction, benchmarks harness |
| **P1** | Core Explorer (MVP) | Navigate, list, sort, open, basic file operations |
| **P2** | Instant Search | Persistent index, real-time updates, as-you-type search |
| **P3** | Power Features | Tabs, dual-pane, preview, filters, bulk rename, themes |
| **P4** | Hardening and Release | Installer, signing, crash reports, accessibility, performance pass |
| **P5 (Future)** | Device Link | Windows ⇄ Android discovery, pairing, transfer, remote browse |

---

## 4. Functional Requirements

Priority key: **M** = Must, **S** = Should, **C** = Could.

### 4.1 File browsing (P1)

| ID | Requirement | Pri |
|---|---|---|
| FB-01 | Show drives, Quick Access (pinned folders), Recent, and the Recycle Bin in a sidebar | M |
| FB-02 | Directory listing in Details, List, and Grid/Thumbnail views | M |
| FB-03 | Virtualized rendering: only visible rows are rendered, so folders with 500k+ entries scroll smoothly | M |
| FB-04 | Breadcrumb address bar with editable path mode and path autocomplete | M |
| FB-05 | Back / Forward / Up navigation with history | M |
| FB-06 | Columns: Name, Date modified, Type, Size (resizable, reorderable, show/hide) | M |
| FB-07 | Sorting by any column, ascending/descending, folders-first option, natural (numeric-aware) sort | M |
| FB-08 | Grouping (by type, date, size range) | S |
| FB-09 | Hidden and system files toggle | M |
| FB-10 | Multi-select (click, Shift, Ctrl, rubber-band, keyboard) | M |
| FB-11 | Async loading with progressive results: the UI never blocks on slow or network drives | M |
| FB-12 | Native file icons and cached thumbnails for images, videos, and documents | M |
| FB-13 | Support for long paths (`\\?\`), UNC paths, and mapped network drives | M |
| FB-14 | Browse inside ZIP archives as folders (read-only) | C |

### 4.2 File operations (P1–P3)

| ID | Requirement | Pri |
|---|---|---|
| FO-01 | Copy, Cut, Paste, Delete (to Recycle Bin or permanent), Rename, New Folder/File | M |
| FO-02 | Interoperable clipboard with Windows Explorer and other apps (CF_HDROP) | M |
| FO-03 | Drag and drop within the app and to/from other Windows apps | M |
| FO-04 | Background operation queue with progress, speed, ETA, pause/resume/cancel | M |
| FO-05 | Conflict handling (skip, replace, keep both, apply to all) | M |
| FO-06 | **Undo/Redo** for rename, move, copy, and delete (to Recycle Bin) | S |
| FO-07 | Fast, buffered, parallel copy for large files and many small files | S |
| FO-08 | Bulk rename (pattern, regex, counters, preview before apply) | S |
| FO-09 | Open with default app, "Open with…", and "Open in terminal" | M |
| FO-10 | Properties dialog (size, attributes, timestamps, folder size computed in the background) | M |
| FO-11 | Windows shell context-menu integration (native right-click items from installed apps) | S |
| FO-12 | Compress to ZIP / extract ZIP | C |

### 4.3 Search (P2) — **the flagship feature**

| ID | Requirement | Pri |
|---|---|---|
| SR-01 | **Global as-you-type search** across all indexed drives; first results shown in ≤ 10 ms after a keystroke on a 1M-entry index | M |
| SR-02 | Search never blocks the UI; each keystroke cancels the previous query | M |
| SR-03 | Matching modes: substring (default), prefix, fuzzy, exact, case-sensitive toggle, whole-word, regex | M |
| SR-04 | Query operators: `ext:rs`, `type:image`, `size:>100mb`, `modified:>2025-01-01`, `path:src`, `dir:`/`file:`, `-exclude`, `"exact phrase"`, `a OR b` | M |
| SR-05 | Scope control: everywhere, current folder (recursive), selected drives, custom locations | M |
| SR-06 | Result ranking: match quality, name over path, recency, and frequency of opening | S |
| SR-07 | Match highlighting in results and keyboard-first navigation (↑/↓/Enter/Ctrl+Enter to reveal in folder) | M |
| SR-08 | **Real-time index updates**: created, renamed, moved, and deleted files appear in search within ~1 s | M |
| SR-09 | Index persisted to disk; warm start loads usable results in < 500 ms, then reconciles changes in the background | M |
| SR-10 | Initial index build shown with progress; search is usable while indexing (partial results flagged) | M |
| SR-11 | Exclusion rules (e.g. `node_modules`, `.git`, `target`, system folders) configurable globally and per location, with `.gitignore` awareness | S |
| SR-12 | **File content search** (full-text) for text/code files, opt-in per location | S |
| SR-13 | Search history, saved searches, and pinned searches | S |
| SR-14 | Global hotkey (e.g. `Ctrl+Alt+Space`) opens a quick-search overlay from anywhere | S |
| SR-15 | Search by file hash or find duplicates (size → partial hash → full hash) | C |
| SR-16 | Semantic/natural-language search (local, on-device) | C (future) |

### 4.4 Productivity features (P3)

| ID | Requirement | Pri |
|---|---|---|
| PF-01 | **Tabs** with drag-reorder, restore-on-restart, and middle-click close | M |
| PF-02 | **Dual-pane** mode for fast copy/move between folders | S |
| PF-03 | **Command palette** (`Ctrl+Shift+P`) for every action | S |
| PF-04 | Quick Preview pane (spacebar): images, text/code with syntax highlighting, Markdown, PDF first page, audio/video metadata | S |
| PF-05 | Filters on the current folder (type, size, date, name) with live updating | M |
| PF-06 | Favorites, tags/colour labels, and notes on files (stored in the app DB, not in the files) | C |
| PF-07 | Disk usage visualizer (treemap) to find what is eating space | C |
| PF-08 | Themes (light, dark, system) and accent colour; density options (compact/comfortable) | M |
| PF-09 | Fully customizable keyboard shortcuts with import/export | S |
| PF-10 | Session restore (tabs, panes, scroll positions) | S |
| PF-11 | Copy path / copy as relative path / copy file name variants | M |
| PF-12 | Portable mode (settings stored beside the executable) | C |

### 4.5 Settings and system integration

| ID | Requirement | Pri |
|---|---|---|
| SY-01 | Settings UI and a human-editable config file (TOML) | M |
| SY-02 | Opt-in anonymous crash reports and usage metrics; fully off by default | M |
| SY-03 | Auto-update with signature verification | S |
| SY-04 | "Open in Swift" Explorer context-menu entry (optional installer checkbox) | C |
| SY-05 | Localisation framework (English first, ready for more) | S |

### 4.6 Future: Device Link (Windows ⇄ Android) — design now, build in P5

| ID | Requirement | Pri |
|---|---|---|
| DL-01 | Discover Android devices on the same network (mDNS) and via QR-code pairing | M |
| DL-02 | Secure, one-time pairing with mutual authentication; trusted-device list with revoke | M |
| DL-03 | Browse remote (phone) files as a virtual drive in the sidebar, with the same UI, sorting, and search | M |
| DL-04 | Transfer files and folders both ways with resume, integrity check, and progress | M |
| DL-05 | Remote thumbnails and preview streamed on demand | S |
| DL-06 | Remote search (the phone maintains its own index; queries sent over the link) | S |
| DL-07 | USB (ADB/AOA) fallback transport and Wi-Fi Direct | C |
| DL-08 | Clipboard and "send to phone" from the context menu | C |

---

## 5. Non-Functional Requirements

### 5.1 Performance targets (measured on a mid-range laptop, NVMe SSD, 8 GB RAM)

| Metric | Target |
|---|---|
| Cold start to interactive window | ≤ 300 ms |
| Open a folder with 10,000 entries | ≤ 50 ms to first paint |
| Open a folder with 500,000 entries | First screen ≤ 150 ms; full list streamed in background |
| Scrolling | Stable 120 FPS on 120 Hz displays (≥ 60 FPS minimum), no frame over 16 ms |
| Search latency (1M indexed entries) | p50 ≤ 3 ms, p95 ≤ 10 ms, p99 ≤ 25 ms |
| Initial index, NTFS fast path | ≥ 1M files in ≤ 30 s |
| Initial index, generic walker | ≥ 1M files in ≤ 3 min |
| Idle CPU | < 0.5 % |
| Memory (UI + 2M-entry index) | ≤ 350 MB resident |
| Index on disk | ≤ 150 bytes per entry on average |
| Installer size | ≤ 25 MB |

> Each target must have an automated benchmark (see §10). A regression of more than 10 % blocks a release.

### 5.2 Reliability
- No data loss: file operations are verified, atomic where possible, and recoverable on crash.
- Index corruption is detected (checksum) and automatically rebuilt.
- Panics are caught at task boundaries; one failing task never kills the app.
- Graceful handling of removed drives, access-denied folders, locked files, and path edge cases.

### 5.3 Security and privacy
- Least privilege: runs unelevated by default. Elevated access (for the fast NTFS indexing path) is optional and handled by a separate, minimal, signed helper service, never by running the whole UI as admin.
- All data stays local. No file names or paths are ever transmitted without explicit user action.
- Future transfer layer: end-to-end encryption, authenticated pairing, no plaintext on the wire.
- Dependency auditing in CI (`cargo-audit`, `cargo-deny`); reproducible builds with a pinned toolchain and `Cargo.lock` committed.
- Code-signed binaries and installer.

### 5.3.1 Accessibility
- Full keyboard operability, visible focus, and high-contrast theme.
- Screen-reader support is a tracked risk (see §12); target UI Automation integration via AccessKit if GPUI support matures, or a custom bridge otherwise.

### 5.4 Compatibility
- Windows 10 21H2+ and Windows 11, x64; DPI-aware (per-monitor v2), multi-monitor, IME input (CJK) support.
- Full Unicode filenames, case-insensitivity rules of NTFS, and reserved names handled correctly.

### 5.5 Maintainability
- `#![forbid(unsafe_code)]` in all crates except a tiny, audited `platform-windows` crate where `unsafe` is required for FFI.
- Clippy (pedantic subset), rustfmt, and docs enforced in CI; public APIs documented.
- Minimum 80 % line coverage on core, indexer, and search crates.

---

## 6. System Architecture

### 6.1 Architectural principles
1. **Hexagonal (ports and adapters)**: the domain core knows nothing about GPUI or Windows APIs.
2. **Unidirectional data flow**: UI dispatches actions → state updates → views re-render.
3. **UI thread is sacred**: all I/O, indexing, and search run off the UI thread; results are delivered through channels/GPUI entities.
4. **Streaming everywhere**: results are streamed in batches rather than returned as one big list.
5. **Cancellation by design**: every long task takes a cancellation token.
6. **Transport-agnostic file model**: a "location" can be local or remote, which is what makes the Android phase additive rather than invasive.

### 6.2 High-level diagram

```
┌──────────────────────────────────────────────────────────────────────┐
│                         app (binary, GPUI UI)                        │
│  views · components · actions · keymaps · themes · state entities    │
└───────────────┬──────────────────────────────────────────────────────┘
                │ commands / events (typed, async)
┌───────────────▼──────────────────────────────────────────────────────┐
│                      core (pure domain logic)                        │
│  explorer-service · selection · history · ops-queue · settings       │
│  query-parser · ranking · undo-stack                                 │
└───┬───────────────┬────────────────┬─────────────────┬───────────────┘
    │ ports (traits)│                │                 │
┌───▼───────┐  ┌────▼───────┐  ┌─────▼──────┐   ┌──────▼───────────────┐
│ vfs       │  │ indexer    │  │ search     │   │ transfer (FUTURE)    │
│ Location  │  │ MFT / USN  │  │ in-memory  │   │ protocol · session   │
│ trait:    │  │ walker     │  │ engine +   │   │ discovery · crypto   │
│ Local,    │  │ watcher    │  │ content    │   │ (shared w/ Android   │
│ Remote*   │  │ persist    │  │ index      │   │  via FFI bridge)     │
└───┬───────┘  └────┬───────┘  └─────┬──────┘   └──────────┬───────────┘
    │               │                │                     │
┌───▼───────────────▼────────────────▼─────────────────────▼───────────┐
│          platform-windows (windows-rs: shell, icons, MFT, USN, COM)  │
└──────────────────────────────────────────────────────────────────────┘
```

### 6.3 Cargo workspace layout

```
swift/
├─ Cargo.toml                 # workspace, shared lints, pinned versions
├─ rust-toolchain.toml        # pinned stable toolchain
├─ deny.toml  clippy.toml  rustfmt.toml
├─ crates/
│  ├─ app/                    # GPUI application: windows, views, components
│  ├─ core/                   # domain models, services, ports (traits)
│  ├─ vfs/                    # Location trait + local filesystem adapter
│  ├─ indexer/                # MFT/USN fast path, generic walker, watcher
│  ├─ search/                 # in-memory index, query engine, ranking
│  ├─ store/                  # persistence (index snapshots, settings, history)
│  ├─ preview/                # thumbnails, syntax highlight, markdown render
│  ├─ ops/                    # copy/move/delete engine, undo journal
│  ├─ platform-windows/       # all Windows FFI (only crate allowed unsafe)
│  ├─ protocol/               # (future) wire protocol, shared with Android
│  ├─ transfer/               # (future) sessions, discovery, resume, crypto
│  └─ testkit/                # fixtures, fake filesystems, bench data generators
├─ xtask/                     # build, package, bench, release automation
├─ benches/                   # criterion benchmarks
├─ docs/                      # ADRs, architecture, protocol spec
└─ installer/                 # WiX / MSIX packaging
```

### 6.4 Key design decisions

#### 6.4.1 UI layer (GPUI)
- Use GPUI entities for state, `uniform_list` (virtualized list) for file lists, and custom elements for the grid view.
- Component library: build an internal `ui` module; optionally adopt the community `gpui-component` crate for common widgets, after a license and maintenance review.
- GPUI is pre-1.0 and its API changes. **Pin GPUI to a specific git revision**, isolate it behind the `app` crate only, and keep an upgrade routine (see §12).
- Rendering: GPU-accelerated (DirectX on Windows); no web view, no Electron-style overhead.

#### 6.4.2 Virtual File System abstraction
```rust
// Illustrative — core port
#[async_trait]
pub trait Location: Send + Sync {
    fn id(&self) -> LocationId;                       // local drive, device, etc.
    async fn list(&self, path: &VPath, sink: EntrySink, cancel: CancelToken) -> Result<()>;
    async fn stat(&self, path: &VPath) -> Result<Entry>;
    async fn open_read(&self, path: &VPath) -> Result<Box<dyn AsyncRead + Send>>;
    async fn thumbnail(&self, path: &VPath, size: ThumbSize) -> Result<Thumbnail>;
    // write, rename, delete, copy... with capabilities flags
    fn capabilities(&self) -> Capabilities;           // e.g. can_watch, can_search, can_trash
}
```
The Local adapter ships in Phase 1. In P5 a `RemoteLocation` (Android over the protocol) implements the same trait, so browsing, sorting, previews, and operations work unchanged.

#### 6.4.3 Indexer
Two strategies behind one `IndexSource` trait:

1. **NTFS fast path**: read the Master File Table directly and follow the **USN Change Journal** for live updates. This is how the fastest Windows search tools reach near-instant indexing. Requires a privileged volume handle, so it is provided by an *optional elevated helper* (a small Windows service or on-demand elevated process) that streams entries to the main app over a local named pipe.
2. **Generic fallback**: parallel directory walker (`jwalk` or `ignore`) plus `ReadDirectoryChangesW` watching (via `notify`). Used for FAT/exFAT, network drives, non-elevated mode, and removable media.

Start-up sequence: load persisted snapshot → serve searches immediately → replay USN journal / rescan deltas → emit change events.

#### 6.4.4 Search engine
- **Data layout**: a compact, cache-friendly arena: names in one contiguous lowercase byte pool, plus a parallel array of `{name_offset, name_len, parent_id, size, mtime, flags}`. Full paths are reconstructed lazily by walking `parent_id`.
- **Matching**: SIMD-accelerated substring scan (`memchr`/`memmem`) over the pool, split into chunks and executed in parallel with `rayon`; early-exit once enough top-ranked results are found; results streamed in batches.
- **Fuzzy**: `nucleo` matcher for ranked fuzzy results on a pre-filtered candidate set.
- **Filters** (`ext`, `size`, `date`, `type`) run on the compact metadata array before string matching, to shrink the candidate set.
- **Content search**: optional separate index (`tantivy`, pure Rust) for text files, or on-demand ripgrep-style scanning (`grep-searcher`, `grep-regex`) for scoped folders.
- **Query pipeline**: parse → plan (choose the cheapest filters first) → execute (parallel) → rank → stream → UI. Each stage is cancellable.
- **Concurrency model**: the index is read-mostly; use an `ArcSwap`/RCU-style snapshot for readers with a single writer thread applying batched updates, so searches never wait on index writes.

#### 6.4.5 Persistence
- Index snapshot: memory-mappable binary format (`rkyv` zero-copy or `postcard`) with versioning and checksum.
- Metadata/settings/history/tags: `redb` (pure-Rust embedded key-value DB) instead of SQLite (a C library) to honour the pure-Rust goal.
- Config: TOML via `serde` + `toml`.

#### 6.4.6 Concurrency
- GPUI's own executors for UI-bound async work.
- A dedicated `rayon` pool for CPU-bound work (search, hashing, thumbnails); a bounded I/O pool for file operations.
- `crossbeam-channel` / `flume` for worker communication; `parking_lot` for fast locks; avoid blocking the UI thread under any circumstance (enforced by a debug-build "UI stall detector").
- For the future networking layer, run a separate `tokio` runtime inside the `transfer` crate only, keeping it isolated from GPUI's executor.

#### 6.4.7 File operations engine
- Operations are described as plans (jobs) → executed by workers → progress events → undo journal entries.
- Use Windows `CopyFile2` / block cloning (ReFS) where available via `platform-windows`; fallback to a buffered, parallel pure-Rust copier.
- Every operation is idempotent and resumable at the job level.

#### 6.4.8 Error handling and observability
- `thiserror` for typed library errors; `anyhow`/`miette` only at the application boundary with user-friendly messages.
- Structured logging with `tracing` (+ rolling file appender); a built-in "Diagnostics" view for index stats and timings.
- Crash handling via `minidumper`/`crash-handler` (pure Rust) with opt-in upload.

---

## 7. Technology Stack (Rust-first)

### 7.1 Dependency policy
1. Prefer **pure-Rust** crates; avoid C/C++ FFI libraries where a mature Rust alternative exists.
2. Every dependency must be: actively maintained, permissively licensed (MIT/Apache-2.0/BSD), audited by `cargo-deny`, and justified in an ADR if it is large.
3. Windows OS access uses the official **`windows`** crate (Microsoft-maintained Rust bindings). It is the only unavoidable "system" dependency and is confined to `platform-windows`.
4. Pin versions; update on a schedule via Renovate/Dependabot with CI gating.

### 7.2 Proposed crates

| Area | Crate(s) | Notes |
|---|---|---|
| UI | `gpui` (pinned git rev), optionally `gpui-component` | Core UI framework |
| Windows APIs | `windows` | Shell, icons, MFT/USN, COM, clipboard, DnD |
| Async / concurrency | `smol` (GPUI-compatible), `rayon`, `crossbeam-channel` or `flume`, `parking_lot`, `arc-swap`, `dashmap` | |
| Directory walking | `jwalk`, `ignore` | Parallel walkers, `.gitignore` support |
| File watching | `notify` | Fallback to USN when available |
| Search / matching | `memchr`, `aho-corasick`, `nucleo`, `regex`, `fst` | `fst` for prefix/autocomplete structures |
| Full-text (optional) | `tantivy`, `grep-searcher`, `grep-regex` | |
| Persistence | `redb`, `rkyv` or `postcard`, `serde`, `toml` | No C-based SQLite |
| Images / thumbnails | `image`, `fast_image_resize`, `resvg` (SVG) | |
| Syntax highlighting / preview | `syntect` (pure-Rust regex backend) or `tree-sitter`, `pulldown-cmark` | |
| Archives | `zip`, `tar`, `flate2` | |
| Errors / logging | `thiserror`, `anyhow`/`miette`, `tracing`, `tracing-subscriber`, `tracing-appender` | |
| Testing | `proptest`, `criterion`, `insta`, `tempfile`, `mockall` | |
| Future networking | `quinn` (QUIC), `rustls`, `rcgen`, `mdns-sd`, `prost` (protobuf), `snow` or `spake2` (pairing) | See §9 |

> **Honest note on "fully Rust":** the application logic, UI, indexing, search, storage, and future networking can all be 100% Rust. Windows itself exposes its features (shell icons, clipboard, MFT, drag and drop) through COM/Win32 APIs, which Rust reaches through the official `windows` bindings. This is still Rust code, but it is the one place `unsafe` is allowed.

---

## 8. UX and Design Requirements

### 8.1 Principles
- **Instant feedback**: any action responds within one frame; long work shows progress, never a frozen UI.
- **Keyboard-first, mouse-friendly**: every action has a shortcut; the command palette exposes everything.
- **Familiar, then better**: layout feels like Explorer (sidebar, address bar, list) so there is zero learning curve, with search and tabs elevated to first-class.
- **Calm, minimal UI**: modern Fluent-inspired look, subtle animations (≤ 150 ms), respects "reduce motion".

### 8.2 Main window layout
```
┌─────────────────────────────────────────────────────────────────────┐
│ [Tab1][Tab2][+]                                          ─  □  ✕   │
├──────────────┬──────────────────────────────────────────────────────┤
│ ← → ↑  C:\Users\Name\Projects        │ 🔍 Search everywhere…  (Ctrl+F)│
├──────────────┼──────────────────────────────────────┬───────────────┤
│ Quick Access │ Name        Modified    Type   Size  │  Preview      │
│ Drives       │ ▸ src       today       Folder  —    │  (optional)   │
│ Tags         │   main.rs   2 min ago   Rust   4 KB  │               │
│ Devices ⟵ future: Android phone                    │               │
├──────────────┴──────────────────────────────────────┴───────────────┤
│ 1,204 items · 3 selected · 12.4 MB            Index: ready ● 2.1M   │
└─────────────────────────────────────────────────────────────────────┘
```

### 8.3 Search UX
- `Ctrl+F` or just start typing in the search box; results replace the list live.
- Matched characters highlighted; path shown dimmed; Enter opens, `Ctrl+Enter` reveals in folder, `Alt+Enter` opens properties.
- Filter chips appear for recognised operators (`ext:`, `size:`) and can be clicked or removed.
- Empty, loading, and "still indexing (partial results)" states are explicit and designed.

### 8.4 Default shortcuts (customizable)
`Ctrl+T` new tab · `Ctrl+W` close tab · `Ctrl+L` focus address bar · `Ctrl+F` search · `Ctrl+Shift+P` command palette · `F2` rename · `Del` delete · `Space` preview · `Alt+←/→` back/forward · `Ctrl+Shift+N` new folder · `F6` switch pane.

---

## 9. Future Architecture: Windows ⇄ Android Device Link

Designing this now, even though it is built in P5, prevents costly rewrites.

### 9.1 Principle: one shared Rust core, two UIs
Because the Android app is in Flutter, the best long-term strategy is to put the **protocol, crypto, and transfer logic in Rust** (`protocol` + `transfer` crates) and expose them to Flutter through **`flutter_rust_bridge`**. The Windows app uses the crates directly; the Flutter app calls the same code via FFI. Result: one implementation of pairing, encryption, resume logic, and framing, with zero protocol drift between platforms.

*Alternative:* implement the protocol independently in Dart, kept in sync via a language-neutral spec (Protobuf definitions in `/docs/protocol`). Simpler to start but doubles maintenance and test effort. **Recommendation: shared Rust core.**

### 9.2 Layers

| Layer | Choice | Notes |
|---|---|---|
| Discovery | mDNS/DNS-SD (`mdns-sd`), QR-code fallback | Same Wi-Fi network |
| Pairing | QR contains device ID, public key fingerprint, and one-time secret; PAKE (`spake2`) or Noise (`snow`) handshake | Mutual authentication, no passwords typed |
| Transport | QUIC (`quinn`) with TLS 1.3 (`rustls`); pinned self-signed certs (`rcgen`) | Multiplexed streams, fast, resumable, NAT-friendly on LAN |
| Framing / schema | Protobuf (`prost`) with versioned messages | Broad language support, good for Flutter too |
| File transfer | Chunked (e.g. 1 MiB), parallel streams, BLAKE3 hashing per chunk (`blake3`, pure Rust option) | Resume, integrity, dedupe-ready |
| Fallback transport | USB via ADB or Android Open Accessory | P5+ optional |

### 9.3 Protocol capabilities (v1)
`Hello/Version` · `Auth` · `ListDir` · `Stat` · `ReadFile(range)` · `WriteFile(chunks)` · `Thumbnail` · `Search(query)` · `Watch(subscribe)` · `Ping` · `Cancel`. All requests carry a request ID, support cancellation, and are idempotent where possible.

### 9.4 Android-side responsibilities (Flutter app, out of scope here)
- Scoped Storage / `MANAGE_EXTERNAL_STORAGE` permission handling.
- Foreground service for background transfers.
- Local file index (for remote search).
- Same protocol server via the shared Rust core.

### 9.5 Security model
- Devices must be explicitly paired; trust list stored in the OS credential store (Windows Credential Manager via `windows`; Android Keystore).
- Per-session ephemeral keys (forward secrecy); all traffic encrypted and authenticated.
- User confirms each new device and can set per-device permissions (read-only vs read/write; allowed folders).

---

## 10. Quality Assurance and Testing

| Level | Approach |
|---|---|
| **Unit tests** | Pure logic in `core`, `search`, `indexer`, `ops` (query parser, ranking, sorting, path handling) |
| **Property-based tests** | `proptest` for query parser, path normalization, index merge/update invariants |
| **Integration tests** | Temp directory trees (`tempfile`); real filesystem create/rename/delete scenarios verifying index consistency |
| **Fake FS** | `testkit` in-memory `Location` for deterministic UI/state tests |
| **UI tests** | GPUI test context for view logic; snapshot tests (`insta`) for rendered state where feasible |
| **Benchmarks** | `criterion` benches: index build, query latency at 100k/1M/5M entries, folder listing, sorting, copy throughput; results tracked per commit |
| **Stress / soak** | 24-hour run with continuous file churn; memory-leak and handle-leak checks |
| **Fuzzing** | `cargo-fuzz` on query parser, protocol decoder (future), archive paths |
| **Compatibility** | Windows 10/11 VMs, high-DPI, multi-monitor, long paths, network shares, non-ASCII names |
| **Static analysis** | `clippy`, `cargo-audit`, `cargo-deny`, `cargo-udeps`, `miri` on unsafe-free logic crates where applicable |

### 10.1 Definition of Done (per feature)
Requirement implemented · unit + integration tests · benchmark added if performance-sensitive · documented · accessible via keyboard · no new clippy warnings · reviewed and merged via PR.

---

## 11. DevOps, Release and Operations

- **CI (GitHub Actions, Windows runners)**: fmt → clippy → test → audit/deny → bench-compare → build release.
- **Build profile**: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"` (with a crash handler), `opt-level = 3`, PGO as a later optimization; strip symbols, keep symbol files for crash analysis.
- **Packaging**: MSI via WiX (`cargo-wix`) and/or MSIX; also a portable ZIP.
- **Code signing**: Authenticode certificate; signed installer and updater manifests.
- **Updates**: signed, delta-capable update channel (stable/beta).
- **Versioning**: SemVer; changelog generated from conventional commits.
- **Branching**: trunk-based with short-lived feature branches; protected `main`.
- **Documentation**: ADRs (Architecture Decision Records) in `/docs/adr`, user guide, contributor guide.
- **Telemetry**: strictly opt-in, anonymous, and documented.

---

## 12. Risks and Mitigations

| # | Risk | Impact | Mitigation |
|---|---|---|---|
| R1 | **GPUI is pre-1.0**; API breaks, thin docs, and Windows support is newer than macOS | High | Pin revision; isolate in `app` crate; keep UI logic in framework-agnostic state; schedule upgrade sprints; spike early in P0 |
| R2 | **Accessibility** (screen readers) support in GPUI is limited | High | Track upstream; prototype AccessKit/UI Automation bridge in P0; document the limitation if unresolved |
| R3 | NTFS MFT access needs admin rights | Medium | Optional elevated helper; excellent non-elevated fallback; clear UX explaining the benefit |
| R4 | Text input and IME (CJK) edge cases in a custom UI framework | Medium | Early IME test matrix; rely on GPUI platform text input and test on Windows |
| R5 | Native shell integration (context menu, icons, drag and drop) needs COM and `unsafe` | Medium | Confine to `platform-windows`, thorough tests, review all `unsafe` blocks |
| R6 | Memory growth on very large indexes | Medium | Compact arena layout, snapshot via mmap, configurable exclusions, memory benchmarks in CI |
| R7 | Antivirus false positives for MFT reading or an unsigned binary | Medium | Code signing, reputation building, minimal helper, documented behaviour |
| R8 | Scope creep from extra features | Medium | Strict phase gates; features beyond MVP prioritised by MoSCoW |
| R9 | Android storage permissions and background limits (future) | Medium | Early design review with the Flutter app; foreground service plan |

---

## 13. Acceptance Criteria for Releases

### MVP (end of P2)
- Browses all local drives with sort, select, and the core file operations.
- Search returns first results in ≤ 10 ms (p95) on a 1M-entry index; updates within ~1 s of a file change.
- Meets all "Must" requirements in §4.1–4.3 and the performance targets in §5.1.
- Zero known data-loss bugs; passes the 24-hour soak test.

### v1.0 (end of P4)
- All "Must" and agreed "Should" items complete.
- Signed installer, auto-update, crash reporting, accessibility baseline, documentation.
- Benchmarks demonstrate measurable superiority over Windows Explorer search and large-folder load (published results).

### Device Link v1 (P5)
- Pair a phone in under 15 seconds via QR; browse remote folders; transfer 1 GB over Wi-Fi at ≥ 80 % of link speed with resume after interruption; all traffic encrypted.

---

## 14. Additional Feature Ideas (Creative Backlog)

Sorted by estimated value for customers.

1. **Search-as-a-launcher**: global hotkey overlay that also opens apps and recent folders.
2. **Smart folders / saved searches** that behave like live folders (e.g. "videos over 1 GB modified this month").
3. **Duplicate finder** and **large-file cleaner** with safe, previewed deletion.
4. **Disk usage treemap** to visualize space usage.
5. **Workspaces**: save a set of tabs and panes per project and restore them with one click.
6. **Timeline view**: files grouped by when you touched them, across all drives.
7. **Batch tools**: rename, convert image format, resize images, extract archives.
8. **Git awareness**: show repo status badges and branch in the status bar.
9. **Local semantic search** (on-device embeddings) for natural-language queries — future.
10. **"Send to phone"** and clipboard sync once Device Link ships.
11. **Plugin system** (WASM-based via `wasmtime`) for third-party previews and actions — long-term.
12. **Portable/USB mode** and **encrypted vault folder**.

---

## 15. Open Questions for the Product Owner

1. Is an **optional elevated helper** (for MFT-speed indexing) acceptable, or must the app run strictly unelevated?
2. Is **full-text content search** in scope for v1.0, or file-name search only for now?
3. For the Android phase: **shared Rust core via `flutter_rust_bridge`** (recommended) or an independent Dart implementation?
4. Is **Windows 10 support** required, or can the minimum be Windows 11?
5. Distribution: **direct download / GitHub** only, or also **Microsoft Store (MSIX)**?
6. Is **ARM64 Windows** a launch target or a later release?
7. Final product name and branding.

---

## 16. Suggested Initial Milestones (first 12 weeks)

| Week | Deliverable |
|---|---|
| 1–2 | **P0**: workspace, CI, GPUI window with a virtualized list of 1M fake rows at 120 FPS (the framework spike), accessibility spike |
| 3–4 | VFS `Location` trait, local adapter, async directory listing, navigation, sorting |
| 5–6 | File operations engine, clipboard, drag and drop, icons and thumbnails |
| 7–8 | Generic indexer + search engine v1, query parser, search UI |
| 9–10 | NTFS MFT/USN fast path, persistence, real-time updates, benchmarks vs targets |
| 11–12 | Tabs, preview, settings, theming, hardening, MVP release candidate |

---

*End of document.*
