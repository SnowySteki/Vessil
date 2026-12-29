# Vessil history

[Changelog](#changelog) · [Technical decisions](#technical-decisions)

## Changelog

- 2026-12-29 — Released Vessil v0.2.0 (Windows Portable) with frameless canvases, segmented controls, top-bar Settings popover, redesigned Lighting tab with live glow preview and inline color picker, unified sidebar editors/steppers/toggles across all tabs, locked Keycode Palette sizing, and the `Vessil.WinUi` project rename.

- 2026-12-29 — Made `UnifiedToggleSwitchStyle` inherit `DefaultToggleSwitchStyle` so `MinWidth="0"` overrides WinUI 3's `154px` default toggle width and removes extra right blank space on the Keymap Layer/Layout card (and Macros record toggles), backed by a width assertion in the automated Release smoke test.
- 2026-12-29 — Upgraded sidebar headers on Macros, Tap Dance, Combos, Key Overrides, Alt Repeat, and QMK Settings to match Lighting's clearer `14px` SemiBold header with bottom divider, widened the QMK Settings sidebar to `208px` to match sibling tabs, and left-aligned QMK Settings steppers and toggles beside their labels.
- 2026-12-29 — Unified stepper (`NumberBox`) and toggle (`ToggleSwitch`) typography (`12px`), height (`32px`), stepper width (`160px`), and horizontal label-control row alignment across QMK Settings, Tap Dance, Combos, Key Overrides, Alt Repeat, Lighting, Macros, and Keymap.
- 2026-12-29 — Replaced the `"Options"` text label above the option toggles on Key Overrides and Alt Repeat with a 1px theme-aware horizontal divider.
- 2026-12-29 — Polished the Lighting tab by styling the `"Effects"` sidebar heading like a clear section header with a bottom divider and sizing the inline color spectrum to a true `184x184` square so its border fits snugly without empty side gaps.
- 2026-12-29 — Redesigned the Lighting tab with a frameless live keyboard glow preview above a unified bottom card featuring a clickable Effects sidebar, Brightness/Speed percentage sliders, quick color presets, `#HEX` input, inline Hue/Saturation color spectrum, and a built-in Save Lighting button.
- 2026-12-29 — Stretched Lighting tab cards up to `720px` so the Effect dropdown and Brightness/Speed sliders are wide and easy to use, fixed empty Color swatch buttons (`HorizontalContentAlignment`/`VerticalContentAlignment="Stretch"`) on both VialRGB and RGBLight cards, and moved Read-Only banner spacing onto the collapsible banner.
- 2026-12-29 — Aligned the Macro card top gap with other tabs (moved banner spacing onto the collapsible banner) and removed extra right space and extra toggle height from the Keymap Layer card (`LayerAndLayoutCard`).
- 2026-12-29 — Locked the Keycode Palette Card height to the category sidebar so the sidebar never scrolls or leaves extra bottom space, giving all remaining vertical room to the keyboard canvas.
- 2026-12-29 — Removed the divider left of the Settings button, merged Layer and layout options into one card, fixed the unlock countdown column width so the progress bar stays steady, redesigned Macros, Tap Dance, Combos, Key Overrides, Alt Repeat, and QMK Settings into single-card sidebar editors, and switched Matrix Tester pressed/tested keycaps from green to accent blue.
- 2026-12-29 — Fixed `LayoutOptionsCard` ("Split Bottom Right") to hug its content on a single horizontal row matching Figma, converted Lock/Unlock into a segmented control, and moved Theme and Backdrop selectors into a top-bar Settings gear popover.
- 2026-12-29 — Removed card borders, backgrounds, and padding from the top toolbar, layer bar, and keyboard/matrix canvases; converted Read-Only/Editing, Layer selection, and Win/Mac labels into shared segmented controls.
- 2026-12-29 — Renamed the Windows UI project folder, `.csproj`, and C#/XAML namespaces to `Vessil.WinUi`.
- 2026-12-28 — Vessil 0.1.6 adjusted the backdrop and theme selectors to prevent clipping.

## Technical decisions

All big technical choices are recorded here in plain words with the date and reasoning.

### 2026-12-27 — Architecture: Option A (Rust Core + Native UI per Platform)

- **Decision:** Put all keyboard communication, protocol parsing, layout geometry, keycode decoding, and file handling inside a shared Rust core (`core/vial-core` + `core/vial-ffi`). Build a native C# **WinUI 3** UI for Windows (`ui-windows/`) first, and plan a native Swift **AppKit** UI for macOS (`ui-macos/`) later.
- **Other options considered:**
  - *Pure Rust + WinUI 3:* No official tooling or designer, fragile COM/XAML boilerplate, hard for AI to maintain.
  - *Pure C# + WinUI 3:* Simplest for Windows-only, but cannot share core logic easily with a future native macOS AppKit app.
  - *Shared cross-platform UI (e.g., Tauri, Slint, Flutter):* Ships Windows + macOS from one UI codebase, but less native Windows 11 / macOS integration than WinUI 3 + AppKit.
- **Why Option A:** Native Windows 11 feel (Mica/Acrylic), easy-to-debug C# XAML UI, fast and safe Rust hardware core, and full core reuse when building the macOS AppKit app later.

### 2026-12-27 — Rust-to-UI Bridge: Minimal C ABI + UTF-8 JSON

- **Decision:** Export a small C interface (`vial_core.dll` / `libvial_core.dylib`) with `core/vial-ffi/include/vial_ffi.h`. Every function returns a heap-allocated UTF-8 JSON envelope (`{"ok":true,"data":...}` or `{"ok":false,"error":"..."}`), freed via `vial_free_string`.
- **Other options considered:**
  - *UniFFI (`uniffi-bindgen-cs`):* Extra macro/codegen layer with community-maintained C# bindings.
  - *`csbindgen`:* Fast for raw C structs, but manual memory layout work for complex nested objects and strings.
- **Why C ABI + JSON:** Zero fragile codegen, identical calling pattern from both C# (WinUI 3) and Swift (AppKit), easy to inspect and test, and Vial payloads are tiny so JSON speed is effectively instant.

### 2026-12-27 — LZMA Decompression: Pure Rust `lzma-rs` (XZ + LZMA Auto-Detect)

- **Decision:** Use `lzma-rs` (`0.3`) and auto-detect `.xz` (`0xFD 37 7A 58 5A 00`) vs raw `.lzma` streams, with strict byte caps.
- **Other options considered:**
  - *`xz2` (C `liblzma` bindings):* Requires compiling/linking a native C library on Windows.
- **Why `lzma-rs`:** Pure Rust, compiles cleanly on Windows and macOS with zero extra native dependencies. Verified on a real Sofle (`FC32:0287`) keyboard.

### 2026-12-27 — WinUI 3 Packaging: Unpackaged Self-Contained Windows App SDK & .NET 8

- **Decision:** Configure `ui-windows/Vessil.WinUi` as an unpackaged (`WindowsPackageType=None`), Windows App SDK self-contained (`WindowsAppSDKSelfContained=true`) `.NET 8` desktop app (`Microsoft.WindowsAppSDK 1.7.260224002`), with `PerMonitorV2` DPI awareness in `app.manifest`. For portable release packaging, `package-windows.ps1` runs `dotnet publish --self-contained true` so the .NET 8 runtime (`coreclr.dll`) is bundled alongside the Windows App Runtime.
- **Other options considered:**
  - *MSIX-packaged WinUI 3:* Requires MSIX deployment and signing just to run locally during development.
  - *Framework-dependent .NET / Windows App Runtime:* Requires end users to install the separate .NET 8 Desktop Runtime and/or Windows App Runtime package first.
- **Why unpackaged + self-contained:** Launches directly as a normal `.exe` alongside `vial_core.dll` with zero prerequisites on a clean Windows x64 PC, builds cleanly from the command line (`dotnet build`) without Visual Studio IDE, and keeps fast dev builds (`.\check.ps1` runs `--no-restore`).

### 2026-12-27 — Session Handles in `vial-ffi`: Opaque `u64` IDs & Per-Session Locks

- **Decision:** Keep open keyboard sessions (both `MockVialKeyboard` and `RealHidTransport`) inside a registry map (`HashMap<u64, Arc<Mutex<Session>>>`) in `vial-ffi` and pass opaque `uint64_t` session IDs to C#/Swift. Each session has its own mutex (with poison recovery/removal), `.vil` disk I/O runs outside locks, and a `close_all_epoch` counter cancels any session opens racing with shutdown.
- **Other options considered:**
  - *Raw heap pointers (`*mut Session`):* Risky across languages if a caller double-frees or uses a closed handle.
  - *Single global mutex for all sessions:* Slow USB calls on one keyboard block reads/closes on other sessions.
  - *Stateless open-per-call:* Too slow and disruptive for live key edits, unlock countdown polling, and 50 ms matrix testing.
- **Why `u64` IDs + per-session locks:** Safe against dangling pointers, clean error JSON if a closed ID is called, never bricks the whole registry on a panic, easy single-call cleanup (`vial_close_all_sessions_json`) on window close, and identical across WinUI 3 and AppKit.

### 2026-12-27 — Safe `.vil` Backups: Sibling Temp File + Atomic Replace

- **Decision:** Save `.vil` files by writing pretty JSON to a sibling `.tmp` file, flushing with `sync_all()`, and atomically replacing the target (using Win32 `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH` and retry on Windows sharing/access locks).
- **Why:** Prevents corrupted or half-written backup files if the app crashes or Windows Defender / sync tools briefly hold a lock.

### 2026-12-27 — Real Keyboard Safety: Rust-Enforced Read-Only Mode

- **Decision:** Enforce a `read_only` flag directly inside `core/vial-core` (`ensure_writable()`) and `vial-ffi`, synced to the toolbar **Read-Only Safety** toggle. Real USB keyboards default to **Read-Only ON** inside `vial-ffi` on open (blocking all writes, unlocks, locks, resets, and `.vil` restores even if a UI forgets to check), while the Virtual Test Keyboard defaults to **Off**.
- **Why:** Protects real keyboards from accidental writes or UI bugs during daily inspection or testing while keeping virtual demos immediately interactive.

### 2026-12-28 — Vial v5/v6 Keycodes & VIA v11/v12 Sideloading Rules

- **Decision:** Support both Vial v5 and Vial v6 keycode tables and ranges inside `core/vial-core`, exposing `effective_keycode_protocol`, `effective_macro_protocol`, `macro_supports_delays`, and `macro_supports_ext_keycodes` on `KeyboardSnapshot`. Enforce VIA reply-command checking (`0x01..=0x12`), strict protocol gating for dynamic entries and QMK Settings, and Vial-only guards on sideloaded keyboards.
- **Why:** Upstream Vial changed keycode encodings between v5 and v6 and VIA v11/v12 introduced distinct macro/protocol behaviors; deriving capabilities once in Rust keeps both WinUI 3 and future macOS AppKit accurate.

### 2026-12-27 — Macros Engine & Safe In-Window Recording

- **Decision:** Put all macro binary encoding/decoding (Vial v1 and v2, including zero-avoiding delays and little-endian 16-bit extended keycodes), EEPROM byte measuring, `.vil` conversion, and recorded-keystroke optimization in `core/vial-core/src/macros.rs`. Capture recorded keystrokes strictly inside the active app window using WinUI 3 `PreviewKeyDown`/`PreviewKeyUp` events (no global OS keyboard hooks).
- **Other options considered:**
  - *Global Windows `WH_KEYBOARD_LL` hook:* Captures keys even outside the app, but triggers security/antivirus friction, risks stuck hooks, and cannot be reused safely on macOS.
  - *Encoding macros in C#:* Would duplicate firmware bytecode rules when building the future macOS AppKit UI.
- **Why:** Keeps firmware byte logic shared and unit-tested in Rust while avoiding invasive OS-wide keyloggers.

### 2026-12-27 — Bundled QMK Settings Schema & VIA JSON Sideloading

- **Decision:** Bundle the upstream 7-tab `qmk_settings.json` metadata directly inside `core/vial-core/src/qmk_settings.rs` so both WinUI 3 and future macOS AppKit receive the exact same settings schema via `vial-ffi`. Support VIA JSON sideloading via `inspect_keyboard_with_sideload` with a 4 MiB file cap and safe offline mock testing (`MockVialKeyboard::for_sideload_definition`).
- **Why:** Keeps one single source of truth in Rust with zero extra resource files to copy or lose in portable builds.

### 2026-12-27 — Desktop Polish: Theme Sync, Atomic Settings, Portable Mode & Release Packaging

- **Decision:** Replace one-shot C# brush lookups with reusable `{ThemeResource}` XAML `Style` definitions (`App.xaml` + `ThemeStyles.cs`), sync native title bar/DWM dark mode (`AppWindowTitleBar.PreferredTheme` + `DwmSetWindowAttribute`), store user preferences in versioned atomic `settings.json` (`version: 1`, sibling temp file + `MoveFileExW` retry, never overwriting on read error), support portable mode via `portable.txt`, cap `error.log` at 256 KiB, and release HID sessions on both normal exit and crash handlers. Package Windows x64 Release builds with `smoke-test-release.ps1` and `package-windows.ps1` (`SHA256SUMS.txt` + optional `signtool.exe` signing hook).
- **Other options considered:**
  - *Manual theme rebuild in C#:* Re-reading brushes on `ActualThemeChanged` causes extra rebuilds and flicker, and misses dynamically opened dialogs.
  - *Storing settings in browser/registry:* Violates portable-mode goals and adds platform-specific registry cleanup.
- **Why:** Keeps Light/Dark switching instant and flicker-free, preserves user settings safely against Windows file locks or crashes, supports USB-stick portable installs with the same binary, and gives a repeatable release verification pipeline.

### 2026-12-27 — App Name: Vessil

- **Decision:** Use **Vessil** as the app name (subtitle: *for Vial & VIA keyboards*).
- **Why:** Distinct from the upstream `vial-kb` project and official Vial branding, no keyboard app uses this exact spelling, and it nods to a glass vessel matching the app's translucent UI.
- **Status:** Window title, title bar, `%LOCALAPPDATA%\Vessil`, `Vessil.exe`, virtual keyboard label, and portable release package are branded as **Vessil** (including `ui-windows/Vessil.WinUi`).

### 2026-12-27 — License, Placeholder Logo & Portable-Only Release

- **Decision:** License the project under **GNU GPL v3.0 (`GPL-3.0-or-later`)** (`LICENSE` + Cargo workspace metadata), use the user's placeholder logo at `assets/Vessil.png` (and generated multi-size `ui-windows/Vessil.WinUi/Assets/Vessil.ico`), and ship `v0.1.0` on GitHub as a **Windows x64 portable ZIP only** (`Vessil-v0.1.0-win-x64-portable.zip` with `portable.txt` enabled).
- **Why:** `GPL-3.0-or-later` is cleanly compatible with upstream `vial-kb/vial-gui` (`GPL-2.0-or-later`). The placeholder logo avoids reusing Vial's official branding. Portable ZIP requires no installer and keeps settings/logs in `.\data\`. Windows code signing is deferred to a later release.

### Open Decisions

- **Final app icon & Figma design tokens:** `open` — Placeholder icon (`assets/Vessil.png`) is in use for `v0.1.0`; replace with final Figma artwork and align UI tokens when ready.
- **Windows code signing:** `open` — `v0.1.0` ships unsigned with a SmartScreen note; `package-windows.ps1` already supports `-SignCertThumbprint` (`signtool.exe`, SHA-256 timestamped) once a certificate is configured.
- **macOS AppKit UI:** `open` — Planned as Step 6 reusing `core/vial-core` and `core/vial-ffi` (`libvial_core.dylib`) on a Mac with Xcode.
