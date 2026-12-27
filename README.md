# Vial-NewUI

A modern desktop rewrite of [vial-gui](https://github.com/vial-kb/vial-gui) for configuring Vial-compatible mechanical keyboards.

- **Current status:** Step 5A (Windows Desktop Polish & Release Tooling) implemented — **System/Light/Dark theme sync** (using `{ThemeResource}` styles + native title bar/DWM sync), **mixed-DPI & cursor-monitor bounds**, **versioned atomic `settings.json`**, **portable mode (`portable.txt`)**, **capped `error.log`**, **clean exit / crash HID cleanup**, **Release smoke-test script**, and **Windows packager with SHA-256 checksums & optional signing hook**. Manual desktop testing checklist is saved in `TODO.md`.
- **Planned next:** Step 5B (final app name, license confirmation, icon, and code signing) and Step 6 (macOS native **AppKit** `ui-macos/`).

## Platforms

| Platform | Component | Status |
| :--- | :--- | :--- |
| Windows (x64) | Rust core + FFI DLL + CLI | Step 4 (v2 Parity) implemented & tested on virtual keyboard (Step 2 read-only verified on real Sofle `FC32:0287`) |
| Windows (x64) | WinUI 3 desktop app | Step 5A (Desktop Polish & Release Tooling) implemented; manual desktop test checklist in `TODO.md` |
| macOS | AppKit desktop app | Planned later (Step 6) |

## Prerequisites

- Rust (`rustc` / `cargo` with MSVC build tools on Windows)
- .NET 8 SDK (`Microsoft.DotNet.SDK.8`)
- Git

## Quick Commands

Run the fast check (Rust formatting, Clippy with warnings as errors, unit tests, `vial_core.dll`, and WinUI 3 build):

```powershell
.\check.ps1
```

Build and launch the WinUI 3 prototype app:

```powershell
.\run-winui.ps1
```

Test the virtual built-in keyboard (safe, no hardware required):

```powershell
cargo run -p vial-cli -- inspect --mock
```

List connected Vial/VIA keyboards (read-only):

```powershell
cargo run -p vial-cli -- list
```

Safely inspect a real connected keyboard by its index from `list` (100% read-only — sends no write commands):

```powershell
cargo run -p vial-cli -- inspect --device 0
```

Build the shared C-ABI library (`target\debug\vial_core.dll`) for WinUI 3 / future AppKit:

```powershell
cargo build -p vial-ffi
```

Build the real Release app and run the automated smoke test (startup time, RAM, theme cycle, `settings.json`, `error.log`, clean exit):

```powershell
.\smoke-test-release.ps1
```

Package the Windows x64 Release zip into `dist\` with `SHA256SUMS.txt` (pass `-SignCertThumbprint <thumbprint>` when a code-signing certificate is configured):

```powershell
.\package-windows.ps1
```

## Portable Mode

Settings (`settings.json`) and capped crash logs (`error.log`) normally live in `%LOCALAPPDATA%\Vial-NewUI`. To run in portable mode instead, place an empty `portable.txt` file next to `VialNewUi.WinUi.exe`; the app will show a **Portable** badge in the title bar and store data inside `.\data\`.

## Project Layout

- `core/vial-core/` — USB HID communication, Vial/VIA protocol packets (read/write, unlock, matrix, macros, dynamic entries, lighting, QMK settings, VIA JSON sideloading), LZMA decompression, KLE layout parser, categorized keycode catalog + `"Any"` parser (`M0..` v5/v6, `TD(0)..`), atomic `.vil` backup/restore, and a built-in virtual keyboard.
- `core/vial-ffi/` — Thin C-compatible wrapper (`vial_core.dll` + `include/vial_ffi.h`) exposing session handles and UTF-8 JSON envelopes.
- `core/vial-cli/` — Simple command-line tool to list devices and safely inspect a keyboard read-only.
- `ui-windows/VialNewUi.WinUi/` — Native Windows 11 WinUI 3 desktop app (Mica/Acrylic/Solid backdrop, System/Light/Dark theme sync, mixed-DPI bounds, portable mode, atomic `settings.json`, DPI-aware keyboard canvas, Read-Only Safety toggle, Keymap, Macros, Lighting, Tap Dance, Combos, Key Overrides, Alt Repeat, QMK Settings, Matrix Tester, `.vil` save/load, VIA JSON sideloading).
- `smoke-test-release.ps1` / `package-windows.ps1` — Release verification and zip + SHA-256 packaging scripts (with optional `signtool.exe` signing).
