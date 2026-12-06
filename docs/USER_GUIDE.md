# User Guide

## Getting started

1. Start Vexlore. The window opens on **This PC**, which lists your drives.
2. Click a drive or a quick-access folder in the left sidebar, or double-click a row.
3. Use the toolbar to move around:
   - **←  →** go back and forward.
   - **↑** goes to the parent folder.
   - **⟳** refreshes the view (also F5).
4. Click the address bar to type a path such as `D:\Projects`, then press Enter.
   Press Esc to cancel. Click a segment of the breadcrumb to jump to that folder.
5. To open a folder straight away, pass it on the command line:
   `vexlore.exe "D:\Projects"`.

## Toolbars

There are two rows above the file list.

The **navigation row** has the sidebar toggle, Back, Forward, Up and Refresh, the address
bar, a theme button and the search box.

The **command row** puts the common file actions within reach. Every button shows only
an icon; hover it to see the action and its keyboard shortcut in a tooltip.

| Button | What it does |
|--------|--------------|
| New | Creates a folder and starts renaming it |
| Cut / Copy / Paste | Move or duplicate the selection into the current folder |
| Rename | Renames the single selected item in place |
| Delete | Asks for confirmation, then moves the selection to the Recycle Bin |
| Copy path | Copies the full path of the selection |
| Checksums | Shows SHA-256 and MD5 for the selected file |
| Terminal | Opens the built-in PowerShell / CMD / WSL / Git Bash pane |

Buttons are dimmed when they do not apply, for example Cut with nothing selected. On the
right of the same row are the **Sort**, **Group** and **View** menus.

## Glass and window resizing

Vexlore uses a glassmorphism interface: the window asks Windows for acrylic blur, and the
toolbars, sidebar and file area are translucent rounded panels over it. The theme button
switches between the light and dark glass palettes.

The layout is responsive. As you resize the window:

- The address bar fills the free space and the search box follows the window width, with a
  short eased animation rather than a jump.
- Below about 760 px wide, the sidebar folds into its icon rail to keep the files readable.
  The sidebar button opens it temporarily; resize past the breakpoint to restore the normal
  behaviour.
- In Details view, the Name column gives up width first, then Type and Size disappear, so
  columns never spill off the edge. Widen the window (or collapse the sidebar) to bring
  them back.

Acrylic blur needs Windows 10 version 1803 or newer. If your system or graphics driver
cannot provide it, the same layout is drawn on a solid tinted background.

## Settings

Open Settings with the gear at the bottom of the sidebar, **Ctrl + ,**, or the Settings
item below the drives. Everything applies immediately and is saved automatically.

| Setting | What it does |
|---------|--------------|
| Theme | System, Light or Dark glass. |
| Acrylic blur | Turns the blurred desktop backdrop on or off. With it off, panels are solid. |
| Frost strength | Adjusts how opaque the glass panels are, from 20% (very clear) to 100%. |
| Hidden and system files | Same as Ctrl + H. |
| Default view | The view mode every folder starts in. |
| Shell | The shell new terminal panes launch (PowerShell, CMD, WSL, Git Bash). |

Press **Esc** or click outside the page to close it.

## Views

Use the **View** menu, or the shortcuts, to change how files are shown:

| Shortcut | View |
|----------|------|
| Ctrl + Shift + 1 | Details (columns) |
| Ctrl + Shift + 2 | List (small rows) |
| Ctrl + Shift + 3 | Small icons |
| Ctrl + Shift + 4 | Medium icons |
| Ctrl + Shift + 5 | Large icons |
| Ctrl + Shift + 6 | Tiles (icon with type and size) |

Your choice is remembered for next time. Files show the official logo of their language,
framework or format, in full colour: Python, Rust, Java, Dart/Flutter, TypeScript, React,
Go, C/C++, HTML, Markdown, PDF, Office documents, images, audio, video, archives, and build
files such as `Cargo.toml`, `pom.xml`, `build.gradle`, `go.mod`, `Gemfile` and `Dockerfile`.
Types without a bundled logo fall back to a coloured abbreviation badge.

## Sorting and grouping

- **Sort** menu: by name, date modified, type or size, in ascending or descending order.
  Clicking a column header in Details view does the same thing.
- **Group** menu: group the list by type, date modified or size, or show one plain list.
  Group headings stay pinned above their rows while you scroll.
- Folders always appear first.
- Names sort naturally, so `photo2` comes before `photo10`.

## Selecting

| Action | How |
|--------|-----|
| Select one | Click |
| Add or remove one | Ctrl + click |
| Select a range | Shift + click, or Shift + ↑/↓ |
| Select everything | Ctrl + A |

## Searching

Click the search box (top right), or just start typing while the list has focus.
Results appear as you type and cover the current folder and everything inside it.

| You type | Finds |
|----------|-------|
| `report` | Names that contain "report" (case does not matter) |
| `"final draft"` | Names that contain the exact phrase |
| `-old` | Excludes names that contain "old" (combine with other terms) |
| `ext:pdf,docx` | Files with those extensions |
| `size:>100mb` | Files larger than 100 MB (`<` for smaller, or an exact size) |
| `>100mb` | Shorthand for the same size comparison (spaces are allowed) |
| `type:folder` | Only folders (`type:file` for files only) |
| `type:image` | Categories: image, video, audio, document, archive, code |
| `modified:thisweek` | Changed in the last 7 days (`today`, `month`, `year`, `7d`) |
| `tag:work` | Has every listed tag (`tag:work,urgent`) |
| `untagged` | Has no tags at all (`tagged` for the opposite) |
| `color:red` | Has that colour label (`color:none` for unlabelled) |

Each result shows its folder under its name. Press **Esc** to leave search and return
to the folder. Results are capped at 5,000 matches; narrow the query if you see the note
"showing first 5,000 matches".

Press **Ctrl + A** while the search box is focused to select the whole query (the text is
highlighted); **Backspace** then clears it and returns to the folder in one step.

## Tags and colour labels

Select one or more items and choose **Tags and colour label** from the right-click menu.
Pick one of the seven macOS-style colour dots (or ∅ for none), type tags separated by
commas, and press **Enter** or **Save**. Click the tag field first if you want to place the
caret; the focused field shows an accent border and a caret. Tags are applied to the whole
selection.

Tagged items show a small colour dot before the name and a tag badge such as `#work +1`.
Every colour currently in use appears in the **Colours** section under Devices, with the
number of labelled items. Click a colour to search the current folder for that label.
Tags are stored by path in `%APPDATA%\Vexlore\metadata.toml` and follow the file through
Vexlore's rename, move and copy operations.

## Smart folders

**Smart folders** in the sidebar are saved searches. The starter set includes **Large
files**, **Images this week** and **Untagged files**. Click one to run it; Vexlore shows the
scope in the address bar and the query in the search box. **Esc** returns to the folder.

Click **New smart folder** to save the current query. Give it a name and a query, press
**Tab** to move between the fields, and **Enter** to save. The scope is the folder you are
in when you create it (or your home folder from This PC). The small **x** beside a smart
folder removes it.

Useful queries:

- `size:>100mb` or `>100 MB`
- `type:image modified:thisweek`
- `untagged type:file`
- `tag:work color:red`
- `ext:pdf,docx modified:month`

## Undo

Press **Ctrl + Z** (or use Undo in the background menu) to reverse the last file operation:

| Operation | Undo |
|-----------|------|
| Rename | Restores the previous name |
| Move / Cut + Paste | Moves the items back to where they came from |
| Copy / Send to | Sends the new copies to the Recycle Bin |
| Delete | Restores the items from the Recycle Bin to their original paths |

Undo keeps the last 64 operations for the current session. If an item is locked or a
restore would overwrite something, Vexlore explains the problem and leaves the operation
on the undo stack so you can retry. Tags follow undo as well.

## Quick search from anywhere

Press **Ctrl + Alt + Space** in any application. Vexlore comes to the front and opens a
centered search overlay. Type part of a name; results stream from the folder you last had
open (or your home folder when This PC is shown). Use the up and down arrows to choose a
result and press **Enter** to jump straight to it. **Esc** closes the overlay.

Inside Vexlore, **Ctrl + Space** opens the same overlay. If another program already owns
Ctrl + Alt + Space, Vexlore shows a message in the status bar and the in-app shortcut keeps
working.

## Right-click menu

Right-click a file, a folder, a selection, or empty space in the file list.

| Item | What it does |
|------|--------------|
| Open / Open with | Opens the item, or shows the Windows "Open with" picker |
| Cut / Copy / Paste | The usual clipboard actions |
| Rename / Delete | Same as the toolbar and F2 / Delete |
| Tags and colour label | Opens the tag/colour editor for the selection |
| Send to | Copies the selection to Desktop or Documents |
| Compress to ZIP | Builds a ZIP beside the selection, never overwriting an existing one |
| Checksums | SHA-256 and MD5 for a single file, with copy buttons |
| Verify last copy | Compares the files from the last Vexlore paste with their sources |
| Pin to sidebar | Keeps a folder under **Pinned** in the sidebar; click again to unpin |
| Share / Properties | Opens the matching Windows shell dialog |
| Copy path | Copies the full paths |
| Terminal pane / Open Windows Terminal | Starts a shell in the current folder |

On empty space the menu offers New folder, Paste, Refresh, Select all, the terminal
commands and Verify last copy. Disabled items are dimmed; right-clicking a selected item
keeps the whole selection.

## Built-in terminal

Click **Terminal** in the command row, press **Ctrl + `**, or choose it from the right-click
menu. A pane opens at the bottom of the window, already in the folder you are browsing.

Switch shells with the tabs in the pane header:

- **PowerShell** — the default.
- **CMD** — Command Prompt.
- **WSL** — opens your default Linux distribution at the same folder (requires WSL).
- **Git Bash** — requires Git for Windows.

The last shell you chose is remembered. The header also has restart and close buttons.
While the pane is focused, keys go to the shell: **Ctrl + `** closes it and **F6** returns
keyboard focus to the file list. Use the pane for quick `git`, build or inspection commands
without leaving Vexlore.

## Checksums and verifying copies

Select one file and click **Checksums** (or use the right-click menu). Vexlore streams the
file once and shows both digests; the copy button beside each value puts it on the
clipboard. A read error is shown inside the dialog without disturbing the file list.

After you paste files in Vexlore, choose **Verify last copy** from the right-click menu.
For every file that was copied, Vexlore hashes the source and destination with SHA-256 and
reports Match, Mismatch (with a short explanation) or Failed. This is handy after moving
large files to an external drive.

## Keyboard shortcuts

| Shortcut | Action |
|----------|--------|
| ↑ / ↓ | Move the cursor |
| ← / → | Move by one cell in icon views |
| Shift + arrow keys | Extend the selection |
| Page Up / Page Down | Move one screenful |
| Home / End | Jump to the first or last item |
| Enter | Open the selected item |
| Backspace or Alt + ↑ | Go up one folder |
| Alt + ← / Alt + → | Back / forward |
| F5 | Refresh |
| F2 | Rename the selected item in place |
| Delete | Ask to confirm, then move the selected items to the Recycle Bin |
| Ctrl + A | Select all |
| Ctrl + C / Ctrl + X | Copy / cut the selection |
| Ctrl + V | Paste into the current folder |
| Ctrl + Z | Undo the last rename, move, copy or delete |
| Ctrl + Shift + N | New folder (starts renaming it) |
| Ctrl + Shift + C | Copy the full path of the selected item(s) |
| Ctrl + Shift + 1–6 | Switch view mode (Details, List, Small, Medium, Large, Tiles) |
| Ctrl + B | Show or hide the sidebar |
| Ctrl + F | Focus the search box |
| Ctrl + L | Edit the address bar |
| Ctrl + H | Show or hide hidden and system files |
| Ctrl + T | Open a terminal in the current folder |
| Ctrl + , | Open Settings |
| Ctrl + Space | Open quick search inside Vexlore |
| Ctrl + Alt + Space | Open quick search from any application |
| Ctrl + ` | Show or hide the built-in terminal pane |
| F6 | Leave the terminal and focus the file list |
| Esc | Close a menu, leave search, or clear the selection |
| Double-click | Open the item |

Text fields: Enter confirms, Esc cancels. When a field is first opened, its text is selected,
so typing replaces it. Rename uses the same behaviour: the name appears in place, highlighted,
with the cursor at the end.

## Files and folders

- **Open**: Enter or double-click. Folders open in Vexlore; files open in their default app.
- **Rename**: F2 (or the Rename button), then type the new name and press Enter. The name is
  edited directly in the row or tile, with the old name selected. Esc cancels.
- **New folder**: Ctrl + Shift + N. It is created as "New folder" and ready to rename.
- **Copy, cut, paste**: Ctrl + C, Ctrl + X, then Ctrl + V in the target folder.
  If a name already exists, the copy is named "name (2)" and nothing is overwritten.
- **Delete**: Delete opens a confirmation dialog that names the item (or counts them). Choose
  **Delete** or press Enter to move them to the Recycle Bin; **Cancel**, Esc or a click outside
  the dialog leaves everything untouched. You can restore items from the Recycle Bin.

## Drives and external devices

Vexlore re-checks drives every few seconds. A USB stick, external drive or SD card appears in
**This PC** and the sidebar as soon as Windows gives it a drive letter, and disappears when it
is ejected. All the usual actions (rename, delete, copy, paste, open) work on those drives.

Each drive row shows a thin usage bar and the percentage used. The bar is blue, turning
amber when the drive is over 80% full and red over 92%; hover the drive for the exact free
and total sizes.

Phones that connect over MTP do not get a drive letter, so they are not shown yet; see the
roadmap.

## Hidden and system files

Press **Ctrl + H** to show or hide them. Your choice is remembered for next time.

## Messages

When something goes wrong, a banner appears above the list with a short title and what to do.
Click **×** to close it. Vexlore keeps working in the meantime.

Common messages:

- **Access denied**: you do not have permission. Try another folder, or ask the owner.
- **Drive not ready**: the drive is disconnected or ejected. Reconnect it and press F5.
- **File in use**: another program has the file open. Close that program and try again.
- **Path too long**: move the item closer to the drive root.

## Where Vexlore keeps its data

| What | Where |
|------|-------|
| Settings | `%APPDATA%\Vexlore\settings.toml` (includes pinned folders, smart folders and the last terminal shell) |
| File tags | `%APPDATA%\Vexlore\metadata.toml` |
| Logs | `%LOCALAPPDATA%\Vexlore\logs\` |
| Crash reports | `%LOCALAPPDATA%\Vexlore\crashes\` |

To reset Vexlore, close it and delete the `settings.toml` file.

## Troubleshooting

- **The window is blank or does not open**: update your graphics driver, then restart.
- **Search is slow on a network drive**: network searches are limited by the network. Search a
  smaller folder, or use a more specific query.
- **A folder shows nothing**: check the banner. If it says "could not be opened", the location
  is unavailable or you do not have access.
- **Ctrl + Alt + Space does nothing**: another program owns that hotkey. Vexlore says so in the
  status bar; use **Ctrl + Space** inside Vexlore instead.
- **The terminal says it could not start**: WSL needs a Linux distribution installed, and Git
  Bash needs Git for Windows. Choose PowerShell or CMD to keep working.
- **A pinned folder no longer opens**: the folder was moved or deleted. Unpin it from the
  sidebar context menu.
