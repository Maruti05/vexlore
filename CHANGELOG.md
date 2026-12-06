# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- Right-click context menu for files, folders, multi-selections and empty space: Open,
  Open with, Cut/Copy/Paste, Rename, Delete, Send to (Desktop/Documents), Compress to ZIP,
  Checksums, Verify last copy, Pin to sidebar, Share, Properties, Copy path and terminal
  actions.
- Global quick search: **Ctrl + Alt + Space** brings Vexlore forward and opens a streaming
  search overlay from any application; **Ctrl + Space** works inside the app.
- Built-in terminal pane with PowerShell, CMD, WSL and Git Bash tabs, starting in the
  current folder, with ANSI colours and persisted shell choice.
- SHA-256 and MD5 checksum dialog with copy buttons, and **Verify last copy** which compares
  pasted files against their sources.
- ZIP compression via **Compress to ZIP**, with unique names and folder-tree support.
- Pin any folder to a new **Pinned** sidebar section; the list is saved in settings.
- A Settings page (gear at the bottom of the sidebar, or **Ctrl + ,**) with theme, acrylic
  blur, frost strength, hidden files, default view and terminal shell. Changes apply live
  and save automatically.
- Thin per-drive storage bars in the sidebar with the used percentage; blue normally,
  amber above 80% and red above 92%.
- File tags and colour labels with a right-click editor, applied to the whole selection and
  shown as a colour dot and tag badge in Details and the icon views. Stored per path in
  `%APPDATA%\Vexlore\metadata.toml` and moved with rename/move/copy.
- Smart folders: saved queries in the sidebar with an editor and three starter examples
  (Large files, Images this week, Untagged files). Queries now also support size shorthand
  (`>100mb`), `type:image` and other categories, `modified:thisweek`, `tag:work`, `untagged`
  and `color:red`.
- Undo stack with **Ctrl + Z** for rename, move, copy and delete. Deletes carry their
  Recycle Bin identifiers so they are restored to the original path; undoing a copy sends
  the new copies to the Recycle Bin. The background menu also exposes Undo.
- Official full-colour brand logos for file types (Python, Rust, Java, Dart/Flutter,
  TypeScript, React, Go, C/C++, HTML/CSS, Markdown, PDF, Office, images, media, archives and
  more), from Material Icon Theme (MIT). Types without a logo keep a coloured badge.
- In-place rename, Windows-style: F2 draws an editor in the row or tile, with the current name
  selected and the caret ready, so typing replaces it immediately.
- Delete confirmation dialog: it names the item (or counts the selection) and offers
  Delete/Cancel. Enter confirms, Esc or a click outside cancels.
- Automatic device detection: drives are re-probed every few seconds, so USB drives and SD
  cards appear and disappear without a restart.
- `vexlore.exe <folder>` opens a folder at startup.
- Per-file-type badges: programming languages, documents, images, media and archives each
  get a coloured abbreviation (PY, RS, PDF, DOC, …) when no brand logo exists, in every view.
- Two-row toolbar: navigation on top, and a command row with New, Cut, Copy, Paste, Rename,
  Delete and Copy path, all dimmed when they do not apply.
- Six view modes: Details, List, Small, Medium and Large icons, and Tiles, switchable from
  the View menu or Ctrl + Shift + 1–6. The choice is saved.
- Sort menu (name, date modified, type, size; ascending or descending) and Group menu
  (none, type, date modified, size) with pinned group headings.
- Keyboard navigation extended with Page Up / Page Down, Home / End, and left/right in
  icon views; the list now scrolls only as far as needed to keep the cursor visible.
- Light and dark themes. Default follows the Windows colour mode; the toolbar button cycles System, Light, Dark.
- Collapsible sidebar (Ctrl+B or the toolbar button) with an eased animation; collapsed mode shows icons only.
- Resizable columns: drag the right edge of a column header. Widths are saved.

### Fixed
- Colour labels now use the full macOS system palette (vivid red, orange, yellow, green,
  blue, purple and gray), with larger swatches and tooltips. Colours in use appear in a
  **Colours** section under Devices; clicking one filters the current folder by that label.
- **Ctrl + A** in the search box now selects the whole query (shown highlighted), and
  **Backspace** clears it and leaves search in one step. The address bar and rename field
  behave the same way.
- Modal pages (Settings, tag and smart-folder editors, checksum/verify dialogs and quick
  search) now occlude the window and swallow right-clicks and wheel events, so they can no
  longer open menus or scroll the file list underneath.
- The tag field is now click-to-focus and shows a caret and focus ring; the placeholder no
  longer looks like typed text.
- The drive capacity bar stays inside the sidebar row and disappears with the collapsed
  icon rail, along with its percentage.
- Smart folders now sit below the Devices section in the sidebar.
- Row values now line up with their column headers.
- Deleting no longer crashes the app: the Recycle Bin helper now uses a multi-threaded COM
  apartment, matching the worker thread GPUI runs file operations on.
- The search box no longer echoes the text being typed into the address bar or a rename.

### Changed
- Glassmorphism visual refresh: the window uses Windows acrylic blur with translucent,
  rounded panels, soft shadows and a light/dark glass palette.
- The acrylic is applied with the Windows 11 DWM system backdrop (`window-vibrancy`), so
  the light theme is visibly frosted too. A Settings switch turns it off, and the frost
  slider adjusts panel opacity.
- Responsive layout: the address bar, search box and sidebar follow the window with a
  smooth ease-in-out animation (260 ms for toggles, 120 ms while dragging the window), the
  sidebar auto-collapses below a narrow breakpoint, and Details hides Type and Size before
  columns can clip.
- The toolbars are icon-only now. Hovering any button shows a tooltip with the action and
  its keyboard shortcut, and the theme switcher sits next to the sidebar toggle.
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
