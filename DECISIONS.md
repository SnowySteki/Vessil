# Technical Decisions

All big technical choices are recorded here in plain words with the date and reasoning.

## 2026-12-27 — Architecture: Option A (Rust Core + Native UI per Platform)

- **Decision:** Put all keyboard communication, protocol parsing, layout geometry, keycode decoding, and file handling inside a shared Rust core (`core/vial-core` + `core/vial-ffi`). Build a native C# **WinUI 3** UI for Windows (`ui-windows/`) first, and plan a native Swift **AppKit** UI for macOS (`ui-macos/`) later.
- **Other options considered:**
  - *Pure Rust + WinUI 3:* No official tooling or designer, fragile COM/XAML boilerplate, hard for AI to maintain.
  - *Pure C# + WinUI 3:* Simplest for Windows-only, but cannot share core logic easily with a future native macOS AppKit app.
  - *Shared cross-platform UI (e.g., Tauri, Slint, Flutter):* Ships Windows + macOS from one UI codebase, but less native Windows 11 / macOS integration than WinUI 3 + AppKit.
- **Why Option A:** Native Windows 11 feel (Mica/Acrylic), easy-to-debug C# XAML UI, fast and safe Rust hardware core, and full core reuse when building the macOS AppKit app later.

## 2026-12-27 — Rust-to-UI Bridge: Minimal C ABI + UTF-8 JSON

- **Decision:** Export a small C interface (`vial_core.dll` / `libvial_core.dylib`) with `core/vial-ffi/include/vial_ffi.h`. Every function returns a heap-allocated UTF-8 JSON envelope (`{"ok":true,"data":...}` or `{"ok":false,"error":"..."}`), freed via `vial_free_string`.
- **Other options considered:**
  - *UniFFI (`uniffi-bindgen-cs`):* Extra macro/codegen layer with community-maintained C# bindings.
  - *`csbindgen`:* Fast for raw C structs, but manual memory layout work for complex nested objects and strings.
- **Why C ABI + JSON:** Zero fragile codegen, identical calling pattern from both C# (WinUI 3) and Swift (AppKit), easy to inspect and test, and Vial payloads are tiny so JSON speed is effectively instant.

## 2026-12-27 — LZMA Decompression: Pure Rust `lzma-rs` (XZ + LZMA Auto-Detect)

- **Decision:** Use `lzma-rs` (`0.3`) and auto-detect `.xz` (`0xFD 37 7A 58 5A 00`) vs raw `.lzma` streams, with strict byte caps.
- **Other options considered:**
  - *`xz2` (C `liblzma` bindings):* Requires compiling/linking a native C library on Windows.
- **Why `lzma-rs`:** Pure Rust, compiles cleanly on Windows and macOS with zero extra native dependencies. Verified on a real Sofle (`FC32:0287`) keyboard.

## 2026-12-27 — WinUI 3 Packaging: Unpackaged Self-Contained Windows App SDK

- **Decision:** Configure `ui-windows/VialNewUi.WinUi` as an unpackaged (`WindowsPackageType=None`), Windows App SDK self-contained (`WindowsAppSDKSelfContained=true`) `.NET 8` desktop app (`Microsoft.WindowsAppSDK 1.7.260224002`), with `PerMonitorV2` DPI awareness in `app.manifest`.
- **Other options considered:**
  - *MSIX-packaged WinUI 3:* Requires MSIX deployment and signing just to run locally during development.
  - *Framework-dependent Windows App Runtime:* Requires end users to install the separate Windows App Runtime package first.
- **Why unpackaged + self-contained:** Launches directly as a normal `.exe` alongside `vial_core.dll`, builds cleanly from the command line (`dotnet build`) without Visual Studio IDE, and simplifies portable/future distribution.

## Open Decisions

- **Project license:** `open` — Upstream `vial-kb/vial-gui` is **GPL-2.0-or-later**. We are writing this implementation cleanly from the public protocol structure, and we should confirm the exact license before publishing or distributing binaries.
- **Final app name & bundle ID:** `open` — Need to check for name conflicts (web, GitHub, app stores) before creating icons, bundle IDs, or installers.
- **Visual design / Figma tokens:** `open` — Starting with a clean Windows 11 Fluent layout matching the original Vial app; will align to a Figma file when provided.
