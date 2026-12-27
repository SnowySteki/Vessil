# Vial-NewUI

A modern desktop rewrite of [vial-gui](https://github.com/vial-kb/vial-gui) for configuring Vial-compatible mechanical keyboards.

- **Current status:** Step 2A prototype — read-only Rust core (`vial-core`), C connector DLL (`vial-ffi`), and safe command-line tester (`vial-cli`).
- **Planned UIs:** Windows 11 native **WinUI 3** (`ui-windows/`, next step) and later macOS native **AppKit** (`ui-macos/`), both sharing the same Rust core.

## Platforms

| Platform | Component | Status |
| :--- | :--- | :--- |
| Windows (x64) | Rust core + FFI DLL + CLI | Built & tested with virtual keyboard (real hardware test pending) |
| Windows (x64) | WinUI 3 desktop app | Not built yet (needs .NET 8 SDK) |
| macOS | AppKit desktop app | Planned later |

## Prerequisites

- **Already needed now:** Rust (`rustc` / `cargo` with MSVC build tools on Windows) and Git.
- **Needed for Step 2B (WinUI 3):** .NET 8 SDK.

## Quick Commands

Run the fast check (formatting, linter with warnings as errors, and unit tests):

```powershell
.\check.ps1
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

- `core/vial-core/` — USB HID communication, Vial/VIA protocol packets, LZMA decompression, KLE layout parser, keycode decoder, and a built-in virtual keyboard.
- `core/vial-ffi/` — Thin C-compatible wrapper (`vial_core.dll` + `include/vial_ffi.h`) returning UTF-8 JSON strings.
- `core/vial-cli/` — Simple command-line tool to list devices and safely inspect a keyboard read-only.
