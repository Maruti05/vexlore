# Privacy Policy

**Vexlore** (the "App") is a file explorer that runs entirely on your computer.

## What the App does with your data

- **No network access.** The App makes no network connections for browsing, search,
  file operations or settings.
- **No telemetry.** Usage metrics and crash uploads are not implemented. If they are added
  in a future version, they will be opt-in, off by default, and documented here first.
- **No account.** The App does not ask you to sign in.

## What is stored on your computer

| Data | Location | Purpose |
|------|----------|---------|
| Settings (hidden files, sort order) | `%APPDATA%\Vexlore\settings.toml` | Remember your preferences |
| Logs (errors and warnings, with file paths) | `%LOCALAPPDATA%\Vexlore\logs\` | Diagnose problems |
| Crash reports (message, location, stack trace) | `%LOCALAPPDATA%\Vexlore\crashes\` | Diagnose crashes |

Logs and crash reports stay on your computer. You can delete these folders at any time.
They may contain file names and paths; review them before sharing one in a bug report.

## Permissions

The App runs with your normal user rights. It does not request administrator rights.
It reads the folders you open and changes files only when you ask it to (copy, move,
rename, delete to the Recycle Bin).

## Contact

Questions about this policy: open an issue at https://github.com/your-org/vexlore/issues
(replace with your real contact before publishing).
