# Vial-NewUI

A modern desktop rewrite of [vial-gui](https://github.com/vial-kb/vial-gui) for configuring Vial-compatible mechanical keyboards.

- **Current status:** Step 2B complete and verified on a real Sofle (`FC32:0287`) — read-only Rust core (`vial-core`), C connector DLL (`vial-ffi`), read-only CLI (`vial-cli`), and Windows 11 **WinUI 3** interactive keyboard canvas + Mica/Acrylic blur prototype (`ui-windows/VialNewUi.WinUi`). Step 3 (v1 core editing features) is next.
- **Planned UIs:** Expanding Windows 11 **WinUI 3** (`ui-windows/`) to v1 editing features next, and later macOS native **AppKit** (`ui-macos/`), both sharing the same Rust core.

## Platforms

| Platform | Component | Status |
| :--- | :--- | :--- |
| Windows (x64) | Rust core + FFI DLL + CLI | Built & tested on virtual keyboard and real Sofle (`FC32:0287`) |
| Windows (x64) | WinUI 3 desktop prototype | Built & verified on desktop with real Sofle (`FC32:0287`) |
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

- `core/vial-core/` — USB HID communication, Vial/VIA protocol packets, LZMA decompression, KLE layout parser, keycode decoder, and a built-in virtual keyboard.
- `core/vial-ffi/` — Thin C-compatible wrapper (`vial_core.dll` + `include/vial_ffi.h`) returning UTF-8 JSON strings.
- `core/vial-cli/` — Simple command-line tool to list devices and safely inspect a keyboard read-only.
