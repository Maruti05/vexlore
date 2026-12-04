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

## Sorting and columns

- Click a column header to sort by it. Click again to reverse the order.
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
| `type:folder` | Only folders (`type:file` for files only) |

Each result shows its folder under its name. Press **Esc** to leave search and return
to the folder. Results are capped at 5,000 matches; narrow the query if you see the note
"showing first 5,000 matches".

## Keyboard shortcuts

| Shortcut | Action |
|----------|--------|
| ↑ / ↓ | Move the cursor |
| Shift + ↑ / ↓ | Extend the selection |
| Enter | Open the selected item |
| Backspace or Alt + ↑ | Go up one folder |
| Alt + ← / Alt + → | Back / forward |
| F5 | Refresh |
| F2 | Rename the selected item |
| Delete | Move the selected items to the Recycle Bin |
| Ctrl + A | Select all |
| Ctrl + C / Ctrl + X | Copy / cut the selection |
| Ctrl + V | Paste into the current folder |
| Ctrl + Shift + N | New folder (starts renaming it) |
| Ctrl + Shift + C | Copy the full path of the selected item(s) |
| Ctrl + F | Focus the search box |
| Ctrl + L | Edit the address bar |
| Ctrl + H | Show or hide hidden and system files |
| Ctrl + T | Open a terminal in the current folder |
| Esc | Leave search, or clear the selection |
| Double-click | Open the item |

Text fields: Enter confirms, Esc cancels. When a field is first opened, its text is selected,
so typing replaces it.

## Files and folders

- **Open**: Enter or double-click. Folders open in Vexlore; files open in their default app.
- **Rename**: F2, then type the new name and press Enter.
- **New folder**: Ctrl + Shift + N. It is created as "New folder" and ready to rename.
- **Copy, cut, paste**: Ctrl + C, Ctrl + X, then Ctrl + V in the target folder.
  If a name already exists, the copy is named "name (2)" and nothing is overwritten.
- **Delete**: Delete moves items to the Recycle Bin. You can restore them from there.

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
| Settings | `%APPDATA%\Vexlore\settings.toml` |
| Logs | `%LOCALAPPDATA%\Vexlore\logs\` |
| Crash reports | `%LOCALAPPDATA%\Vexlore\crashes\` |

To reset Vexlore, close it and delete the `settings.toml` file.

## Troubleshooting

- **The window is blank or does not open**: update your graphics driver, then restart.
- **Search is slow on a network drive**: network searches are limited by the network. Search a
  smaller folder, or use a more specific query.
- **A folder shows nothing**: check the banner. If it says "could not be opened", the location
  is unavailable or you do not have access.
