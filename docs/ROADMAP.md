# Roadmap

Status follows the phases in the PRD (§3.1). Items marked ✅ are in version 0.1.0.

## P0 · Foundation
- ✅ Cargo workspace with pinned toolchain, lints, and CI (fmt, clippy, test, cargo-deny)
- ✅ GPUI window with a virtualised list (`uniform_list`)
- ✅ Filesystem adapter behind typed errors
- ⬜ Benchmark harness (`criterion`) for listing, sorting and search latency
- ⬜ Accessibility spike (AccessKit / UI Automation) (PRD R2)

## P1 · Core Explorer
- ✅ Drives, quick access, folders; back, forward, up, refresh, breadcrumbs, address bar
- ✅ Sorting by name, date, type, size; folders first; natural order
- ✅ Hidden-file toggle, persisted settings
- ✅ Multi-select with click, Ctrl, Shift and keyboard
- ✅ Copy, cut, paste (keep-both), rename, new folder, delete to Recycle Bin
- ✅ Open with default app, open terminal, reveal in Explorer (`shell` module)
- ✅ Columns can be resized (FB-06); reordering and hiding still planned
- ✅ Six view modes: Details, List, Small/Medium/Large icons, Tiles (FB-02)
- ✅ Sort and group menus (name, date, type, size); pinned group headings
- ✅ Per-file-type badges, upgraded to official full-colour brand logos with badge fallback
- ✅ In-place rename with the current name selected (Windows-style)
- ✅ File tags, colour labels and smart folders (saved queries)
- ✅ Undo stack for rename, move, copy and delete (Ctrl + Z, Recycle Bin restore)
- ✅ Built-in terminal pane (PowerShell, CMD, WSL, Git Bash)
- ✅ SHA-256/MD5 checksums and verify-copy after a paste
- ✅ Delete confirmation dialog
- ✅ Automatic detection of removable drives (USB, SD cards)
- ⬜ Native icons (`SHGetFileInfo`) and thumbnails for images and videos (FB-12)
- ✅ Native-style right-click context menu (Open with, Send to, Compress, Pin, Share, Properties)
- ⬜ Clipboard interop with Windows Explorer (CF_HDROP) (FO-02)
- ⬜ Drag and drop (FO-03)
- ⬜ Progress queue with pause, resume, cancel for large copies (FO-04)

## P2 · Instant Search
- ✅ As-you-type, streamed, cancellable search in the current folder
- ✅ Operators: `ext:`, `type:`, `size:`, `"phrase"`, `-exclude`; match highlighting
- ⬜ Index for all drives with real-time updates (SR-01, SR-08, SR-09)
- ⬜ NTFS MFT / USN fast path behind an elevated helper (R3)
- ⬜ Fuzzy matching (`nucleo`) and ranking by recency and frequency (SR-03, SR-06)
- ⬜ Scope selector: everywhere, drives, custom locations (SR-05)
- ✅ Global hotkey quick-search overlay, Ctrl + Alt + Space (SR-14)
- ⬜ Full-text content search (SR-12)

## P3 · Power Features
- ⬜ Tabs with restore on restart (PF-01)
- ⬜ Dual-pane (PF-02)
- ⬜ Command palette, Ctrl+Shift+P (PF-03)
- ⬜ Quick preview with Space (PF-04)
- ⬜ Bulk rename with preview (FO-08)
- ⬜ Themes and density (PF-08)
- ⬜ Keyboard shortcut customisation (PF-09)

## P4 · Hardening and Release
- ✅ Signed-installer workflow (MSI, MSIX, portable ZIP, optional Authenticode signing)
- ✅ Store, winget and Scoop packaging templates
- ⬜ Auto-update with signature verification (SY-03)
- ⬜ Opt-in crash upload (SY-02); crash reports are local-only today
- ⬜ 24-hour soak test and benchmark regression gate (PRD §10)
- ⬜ Localisation framework (SY-05)

## P5 · Device Link (future)
- ⬜ MTP / WPD browsing for phones and cameras (they have no drive letter, so a COM backend is
  needed; the current filesystem adapter cannot see them)
- ⬜ Discovery, pairing, remote browsing, transfer (PRD §9)

## Known limitations in 0.1.0

- Text fields do not support IME (Chinese, Japanese, Korean) composition yet. Keyboard text input works for Latin scripts.
- No mouse text selection inside the address bar; use Ctrl+A, then type to replace.
- Search covers the current folder only; there is no drive-wide index yet.
- File-type logos are a curated bundled set, not the native Windows shell icons.
- View modes show logos and names only; there are no image or video thumbnails yet.
- Phones connected over MTP do not appear: Windows gives them no drive letter.
- Large folders (500k+) list correctly, but a full listing is loaded before display. Streaming is planned.
