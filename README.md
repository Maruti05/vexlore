# Vexlore

**A fast, search-first file explorer for Windows, written in Rust and rendered on the GPU.**

Vexlore opens large folders quickly, filters as you type, and keeps the everyday
actions (copy, move, rename, delete to the Recycle Bin) one keystroke away.
It is built on [GPUI](https://www.gpui.rs/), the GPU-accelerated UI framework from the Zed project.

> Status: **0.1.0 (early release).** Core browsing, search, file operations, the right-click
> menu, quick search, the terminal pane and checksums work. Tabs, dual-pane, preview,
> thumbnails and the NTFS fast indexer are on the roadmap
> (see [docs/ROADMAP.md](docs/ROADMAP.md)).

## Features

- A glassmorphism interface: the window uses Windows acrylic blur, with translucent,
  rounded panels floating over it. Light and dark glass themes, one click apart.
- A Settings page for theme, acrylic blur, frost strength, hidden files, default view and
  the terminal shell; changes apply live and save automatically.
- File tags and colour labels, stored per path and shown beside the file name. A right-click
  editor applies them to the whole selection.
- Smart folders: saved queries such as `size:>100mb`, `type:image modified:thisweek` or
  `untagged`, with a sidebar list and a small editor.
- Undo with **Ctrl + Z** for rename, move, copy and delete (deletes are restored from the
  Recycle Bin).
- Thin drive-usage bars in the sidebar (blue, with amber/red warnings as a disk fills).
- Responsive layout: the search box, address bar and sidebar resize with the window using
  a short eased animation, the sidebar folds away on narrow windows, and Details columns
  drop Type/Size before the table can clip.
- Browse drives, quick-access folders and any folder, including long paths and UNC paths.
- Six view modes (Details, List, Small/Medium/Large icons, Tiles) with a saved preference.
- Per-file-type official logos in full colour: Python, Rust, Java, Dart/Flutter, TypeScript,
  React, Go, C/C++, PDF, Word, images, media, archives and more, with badge fallbacks.
- Sort by name, date, type or size, and group by type, date or size with pinned headings.
- A command toolbar for New, Cut, Copy, Paste, Rename, Delete, Copy path, Checksums and a
  built-in terminal.
- Native-style right-click menus with Open with, Send to, Compress to ZIP, Checksums,
  Verify last copy, Pin to sidebar, Share and Properties.
- Quick search from anywhere: **Ctrl + Alt + Space** opens a search overlay over any
  application; **Ctrl + Space** does the same inside Vexlore.
- Built-in terminal pane (PowerShell, CMD, WSL or Git Bash) that starts in the current folder.
- SHA-256 and MD5 checksums for any file, plus "Verify last copy" after a paste.
- Windows-style in-place rename: F2 selects the current name so typing replaces it.
- Delete asks for confirmation before anything goes to the Recycle Bin.
- USB drives and SD cards appear automatically when plugged in.
- Search as you type, streamed in batches and cancelled on each keystroke:
  `report`, `"final draft"`, `-old`, `ext:rs,toml`, `size:>10mb`, `type:folder`.
- Matches are highlighted; results show their folder.
- Keyboard-first: arrows, Page Up/Down, Home/End, Shift and Ctrl selection, Enter, F2,
  Delete, Ctrl+C/X/V, and more.
  See [docs/USER_GUIDE.md](docs/USER_GUIDE.md#keyboard-shortcuts).
- Safe by default: deletes go to the Recycle Bin, name clashes never overwrite, and
  folders cannot be moved into themselves.
- Friendly error messages instead of raw Windows codes, and the app keeps running after
  a failed operation or a disconnected drive.
- Private: no network access, no telemetry, no administrator rights.

## Quick start

```powershell
# Requirements: Windows 10 21H2+ or Windows 11, Rust 1.100.1 (see rust-toolchain.toml),
# and the Visual Studio C++ Build Tools (MSVC).
git clone https://github.com/Maruti05/vexlore.git
cd vexlore
cargo run -p vexlore
# or open a folder straight away:
cargo run -p vexlore -- "D:\Projects"
```

Full instructions: [docs/SETUP.md](docs/SETUP.md).

## Install

| Channel | Status | Notes |
|---------|--------|-------|
| Microsoft Store (MSIX) | Ready to submit | [docs/PUBLISHING.md](docs/PUBLISHING.md#microsoft-store) |
| MSI installer (WiX) | Build script included | `packaging/wix/build-msi.ps1` |
| Portable ZIP | Build script included | `scripts/package-portable.ps1` |
| winget | Manifest templates | `packaging/winget/` |
| Scoop | Manifest template | `packaging/scoop/vexlore.json` |

## Documentation

| Document | For |
|----------|-----|
| [docs/USER_GUIDE.md](docs/USER_GUIDE.md) | People who use the app |
| [docs/SETUP.md](docs/SETUP.md) | Setting up a development machine |
| [docs/DEVELOPER_GUIDE.md](docs/DEVELOPER_GUIDE.md) | Contributors: workflow, testing, conventions |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | How the code is organised and why |
| [docs/ERROR_HANDLING.md](docs/ERROR_HANDLING.md) | How failures are contained and reported |
| [docs/PUBLISHING.md](docs/PUBLISHING.md) | Store, MSI, winget, Scoop, signing |
| [docs/ROADMAP.md](docs/ROADMAP.md) | What is done and what is next |
| [docs/adr/](docs/adr/) | Architecture decision records |
| [PRD_Rust_GPUI_File_Explorer.md](PRD_Rust_GPUI_File_Explorer.md) | Product requirements |

## Repository layout

```
crates/core     pure logic: entries, sorting, query language, errors, names
crates/fs       filesystem adapter: listings, drives, file ops, shell actions
crates/search   cancellable background search
crates/app      the GPUI application (binary: vexlore.exe)
packaging/      MSIX, WiX, winget, Scoop
scripts/        icon generation, portable ZIP, signing
docs/           guides, ADRs, store listing
```

## Name and trademark

"Vexlore" is the working product name. Before a commercial launch, run a formal trademark
search in the markets where you will sell (see [docs/PUBLISHING.md](docs/PUBLISHING.md#name-and-trademark)).

## License

MIT. See [LICENSE](LICENSE). Third-party licences are checked with `cargo deny`.

File-type logos under `crates/app/assets/icons/brand/` come from
[Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme)
and are used under its MIT licence; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
