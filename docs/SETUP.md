# Setup Guide

This guide takes a clean Windows machine to a running Vexlore build.

## 1. Operating system

- Windows 10 version 21H2 or later, or Windows 11, 64-bit.
- Enable long paths if you work in very deep folders (optional; the app's manifest already opts in):
  `HKLM\SYSTEM\CurrentControlSet\Control\FileSystem\LongPathsEnabled = 1`.

## 2. Visual Studio C++ build tools

GPUI and the Windows resource compiler need the MSVC toolchain.

1. Install [Visual Studio Build Tools 2022](https://visualstudio.microsoft.com/downloads/).
2. In the installer, tick **Desktop development with C++**. Make sure these are included:
   - MSVC v143 build tools (x64)
   - Windows 11 (or 10) SDK (provides `rc.exe`, `makeappx.exe`, `signtool.exe`)
3. Restart the terminal afterwards.

## 3. Rust

Install [rustup](https://rustup.rs/) with the default MSVC host (`x86_64-pc-windows-msvc`).

The repository pins the compiler in `rust-toolchain.toml`. rustup installs it automatically
the first time you run a cargo command in the repository:

```powershell
rustup show          # confirms the pinned toolchain is active
cargo --version
```

## 4. Clone and build

```powershell
git clone https://github.com/your-org/vexlore.git
cd vexlore
cargo build -p vexlore          # debug build, first build takes several minutes (GPUI)
cargo run -p vexlore            # starts the app
```

### Build output location (antivirus tip)

Windows Defender or other real-time scanners sometimes lock files inside `target\` while
Cargo writes them, causing errors such as `os error 32`. If that happens, point Cargo at a
folder outside the repository:

```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\Temp\vexlore-target"
cargo build -p vexlore
```

To make it permanent, add the same `CARGO_TARGET_DIR` value to your user environment variables.

## 5. Optional shells for the built-in terminal

The terminal pane always offers PowerShell and CMD. Two more tabs appear when the tools are
installed:

- **WSL** — install a distribution with `wsl --install` (Windows 11 or Windows 10 21H2+).
- **Git Bash** — install [Git for Windows](https://git-scm.com/download/win). Vexlore looks
  in `%ProgramFiles%\Git\bin\bash.exe`, `%ProgramFiles(x86)%\Git\bin\bash.exe` and
  `%LOCALAPPDATA%\Programs\Git\bin\bash.exe`.

If a shell is missing, choosing it shows a calm message and the other shells keep working.

## 6. Run the tests

```powershell
cargo test --workspace          # 84 unit and integration tests, no GUI needed
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
```

The pure crates (`vexlore-core`, `vexlore-fs`, `vexlore-search`) test without a display.
Running the `vexlore` binary needs a desktop session.

The global quick-search hotkey is **Ctrl + Alt + Space**. If another application already
owns it, Vexlore reports that in the status bar and **Ctrl + Space** still works inside the
app.

## 7. Regenerate icons (optional)

```powershell
powershell -ExecutionPolicy Bypass -File scripts\generate-icons.ps1
```

This rewrites `crates\app\assets\icon.ico` and the Store tiles in `packaging\msix\Assets\`.
Run it after changing the logo, then rebuild.

## 8. Release builds and packages

```powershell
cargo build --release -p vexlore
./scripts/package-portable.ps1 -Version 0.1.0
./packaging/wix/build-msi.ps1 -Version 0.1.0          # needs: dotnet tool install --global wix --version 5.0.2
./packaging/msix/build-msix.ps1 -Version 0.1.0        # needs the Windows SDK
```

Outputs go to `dist\`. See [PUBLISHING.md](PUBLISHING.md) for signing and store submission.

## 9. Troubleshooting

| Symptom | Fix |
|---------|-----|
| `link.exe not found` or `MSVC not found` | Install the C++ build tools (step 2) and open a new terminal. |
| `rc.exe` not found during build | Install the Windows 10/11 SDK through the Visual Studio installer. |
| `os error 32` (file in use) during build | Use `CARGO_TARGET_DIR` outside the repo (step 4). |
| Window does not open, and a dialog says "could not start" | Read the log in `%LOCALAPPDATA%\Vexlore\logs\`. Usually a graphics driver issue; update the GPU driver. |
| Build is very slow the first time | Normal: GPUI and its dependencies compile once. Later builds are incremental. |
