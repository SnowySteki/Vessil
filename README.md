# Vial-NewUI

A modern desktop rewrite of [vial-gui](https://github.com/vial-kb/vial-gui) for configuring Vial-compatible mechanical keyboards.

- **Current status:** Step 4 (v2 Full Parity) implemented and passing automated checks (`.\check.ps1`) against the virtual keyboard — **Keymap**, **Macros** (with safe in-window recorder), **Lighting** (Backlight / RGBLight / VialRGB), **Tap Dance**, **Combos**, **Key Overrides**, **Alt Repeat Key**, **QMK Settings** (all 7 tabs), **Matrix Tester**, atomic `.vil` save/load (covering keymap, encoders, macros, dynamic entries, and QMK settings), and **VIA JSON sideloading**. Manual desktop testing checklist is saved in `TODO.md`.
- **Planned next:** Step 5 (Light/Dark theme sync, mixed-DPI polish, clean exit smoke test, app name/license check, signing, SHA-256 checksums, and macOS native **AppKit** `ui-macos/`).

## Platforms

| Platform | Component | Status |
| :--- | :--- | :--- |
| Windows (x64) | Rust core + FFI DLL + CLI | Step 4 (v2 Parity) implemented & tested on virtual keyboard (Step 2 read-only verified on real Sofle `FC32:0287`) |
| Windows (x64) | WinUI 3 desktop app | Step 4 (v2 Parity) built cleanly (0 warnings/errors); manual desktop test checklist in `TODO.md` |
| macOS | AppKit desktop app | Planned later |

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

## Project Layout

- `core/vial-core/` — USB HID communication, Vial/VIA protocol packets (read/write, unlock, matrix, macros, dynamic entries, lighting, QMK settings, VIA JSON sideloading), LZMA decompression, KLE layout parser, categorized keycode catalog + `"Any"` parser (`M0..` v5/v6, `TD(0)..`), atomic `.vil` backup/restore, and a built-in virtual keyboard.
- `core/vial-ffi/` — Thin C-compatible wrapper (`vial_core.dll` + `include/vial_ffi.h`) exposing session handles and UTF-8 JSON envelopes.
- `core/vial-cli/` — Simple command-line tool to list devices and safely inspect a keyboard read-only.
- `ui-windows/VialNewUi.WinUi/` — Native Windows 11 WinUI 3 desktop app (Mica/Acrylic backdrop, DPI-aware keyboard canvas, Read-Only Safety toggle, Keymap, Macros, Lighting, Tap Dance, Combos, Key Overrides, Alt Repeat, QMK Settings, Matrix Tester, `.vil` save/load, VIA JSON sideloading).
