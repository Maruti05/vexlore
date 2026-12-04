# ADR 0002: No `unsafe`, no elevation, shell actions through `explorer.exe`

- **Status**: Accepted (0.1.0)
- **Date**: 2026-12-04

## Context

The PRD (§5.3, §5.5) requires:

- The app runs unelevated. Any admin-only feature goes to a separate helper.
- `unsafe` is allowed only in a small audited FFI crate.

Opening files, revealing items, and launching a terminal need Windows shell integration.
The usual route is COM (`ShellExecuteEx`, `IFileOperation`), which needs `unsafe`.

## Decision

- Set `unsafe_code = "forbid"` for the whole workspace.
- Open files and folders with `explorer.exe <path>`, reveal items with `explorer /select,<path>`,
  and open terminals with `wt -d` (falling back to `cmd /C start`). All arguments are passed as
  separate process arguments, never through a shell string.
- Delete through the `trash` crate, which handles the Recycle Bin API.
- Keep the app manifest at `asInvoker`, so it never requests elevation.

## Consequences

- No `unsafe` in the codebase today. The app builds and tests without any FFI crate.
- Shell icons, clipboard CF_HDROP, and drag and drop need COM. They will go in a
  `platform-windows` crate, the only place an `unsafe` exception is allowed. That crate
  will need a review before it is merged.
- `explorer.exe` gives the same behaviour as the user expects, including default-app handling.
  It does not allow custom "open with" menus; that is a planned feature.
