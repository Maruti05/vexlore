# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- Light and dark themes. Default follows the Windows colour mode; the toolbar button cycles System, Light, Dark.
- Collapsible sidebar (Ctrl+B or the toolbar button) with an eased animation; collapsed mode shows icons only.
- Resizable columns: drag the right edge of a column header. Widths are saved.

### Fixed
- Row values now line up with their column headers.

### Changed
- Smaller release binary: LTO, one codegen unit, no debug info, and a slimmer logging stack.

## [0.1.0] - 2026-12-04

### Added
- Browse drives ("This PC"), quick-access folders and any folder.
- Sortable columns (name, modified, type, size) with natural number ordering and folders-first.
- Back, forward, up, refresh, editable address bar with clickable breadcrumbs.
- Search-as-you-type inside the current folder, streamed in batches, cancellable, with
  `ext:`, `type:`, `size:`, `"phrase"` and `-exclude` operators and match highlighting.
- Keyboard-first operation: arrows, Shift/Ctrl selection, Enter, F2, F5, Delete, Ctrl+A/C/X/V,
  Ctrl+Shift+N, Ctrl+L, Ctrl+F, Ctrl+H, Ctrl+T, Ctrl+Shift+C.
- Copy, cut, paste with "keep both" conflict naming, rename, new folder, delete to Recycle Bin.
- Open files with their default app, open folders, open a terminal in the current folder.
- Persistent settings (`settings.toml`) for hidden files and sort order.
- Friendly error messages for locked files, missing drives, access denied and long paths.
- Local logs and crash reports; nothing is sent over the network.
- Installers and listings: MSIX (Microsoft Store), WiX MSI, portable ZIP, winget and Scoop manifests.
