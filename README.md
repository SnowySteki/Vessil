<p align="center">
  <img src="assets/Vessil.png" width="128" alt="Vessil logo" />
</p>

<h1 align="center">Vessil</h1>

<p align="center">
  A fast, native desktop configurator for Vial &amp; VIA mechanical keyboards.
</p>

<p align="center">
  <strong>v0.1.5</strong> &nbsp;·&nbsp;
  <strong>GPL-3.0</strong> &nbsp;·&nbsp;
  <strong>Windows x64 (Portable)</strong>
</p>

> **Unofficial client:** Vessil is an independent project and is not affiliated with or endorsed by the official Vial team.

---

## Transparency

This is a personal vibe-coding project built with AI assistance (**Google Antigravity** with **Gemini** models). The current app icon (`assets/Vessil.png`) is an original **placeholder logo** designed in Figma and is separate from the official Vial logo.

## Features

- **Keymap & Layers:** Interactive vector canvas with sized/rotated keys, split layouts, rotary encoders, layout option toggles, searchable keycode palette, Win/Mac labels, and raw QMK `"Any"` keycode input.
- **Macros & Safe Recorder:** Visual step builder (`Text`, `Tap`, `Down`, `Up`, `Delay`), live EEPROM memory bar, and a window-only keystroke recorder (no global OS keyboard hooks).
- **Dynamic Entries:** Edit **Tap Dance**, **Combos**, **Key Overrides**, and **Alt Repeat Key** slots.
- **Lighting:** Configure QMK Backlight, RGBLight, and VialRGB effects, brightness, speed, and color.
- **QMK Settings:** All 7 standard tabs (Magic, Grave Escape, Tap-Hold, Auto Shift, Combo, One Shot Keys, Mouse keys).
- **Matrix Tester:** Live switch testing that polls only while open and unlocked, and blocks keyboard shortcuts/Tab/Alt from interacting with the UI while you test keys.
- **Safe `.vil` Backups:** Atomic temp-file writes and UID validation when saving or restoring backups.
- **VIA JSON Sideloading:** Load local VIA `.json` layout definitions for hardware or virtual testing.
- **Read-Only Safety Toggle:** Automatically turns **ON** whenever a real USB keyboard is connected so nothing writes until you turn it off.
- **Virtual Test Keyboard:** Safe offline built-in keyboard for trying every feature without hardware.
- **Theme, Backdrop & Portable Mode:** System / Light / Dark sync, Mica / Mica Alt / Desktop Acrylic / Solid backdrops, mixed-DPI scaling, and `portable.txt` support.

> *Screenshots coming soon.*

## Download & Install (Windows Portable)

`v0.1.5` is released as a **standalone portable ZIP only** — no installer or separate .NET / Windows App Runtime install required.

1. Download **`Vessil-v0.1.5-win-x64-portable.zip`** and **`SHA256SUMS.txt`** from the [Releases page](https://github.com/SnowySteki/Vessil/releases/latest).
2. Extract the ZIP to any folder you like (for example, a Tools folder or USB drive).
3. Run **`Vessil.exe`**.

Because `portable.txt` is included beside `Vessil.exe`, your `settings.json` and `error.log` stay inside a local `.\data\` folder. Delete `portable.txt` if you prefer storing settings in `%LOCALAPPDATA%\Vessil`.

### Windows SmartScreen & Code Signing

`v0.1.5` is **unsigned** (Windows code signing is planned for a later release). Windows SmartScreen may show a warning on first launch — click **More info → Run anyway** after verifying the SHA-256 checksum below.

### Verify SHA-256 Checksum (PowerShell)

```powershell
Get-FileHash .\Vessil-v0.1.5-win-x64-portable.zip -Algorithm SHA256
```

Compare the printed hash with the matching line in `SHA256SUMS.txt`.

## Platforms

| Platform | Component | Status |
| :--- | :--- | :--- |
| Windows (x64) | Rust core + WinUI 3 desktop app | **Available now** (`v0.1.5` portable ZIP) |
| macOS | Native Swift AppKit app | Planned next (reuses the same Rust core) |
| Linux | — | Not planned yet |

## Help Needed: Testing

Vessil is an early release and I need help testing it! I can only test on my own setup, so feedback from people with different keyboards, monitors, and workflows is very welcome.

- **Try it safely first:** **Read-Only Safety** turns **ON** automatically whenever you connect a real keyboard, and you can test everything offline using the built-in **Virtual Test Keyboard**. (Back up your keymap with **Save .vil** before making edits to a real keyboard.)
- **What helps most:**
  - Confirming whether your Vial or VIA keyboard is detected and displays its layout, encoders, and layers correctly.
  - Testing Macros, Tap Dance, Combos, Key Overrides, Alt Repeat, Lighting, QMK Settings, `.vil` backup/restore, and Matrix Tester.
  - Checking Light/Dark theme switching, Mica/Acrylic/Solid backdrops, and scaling across different resolutions or multi-monitor DPI setups.
- **How to report results:** Open an issue on [GitHub Issues](https://github.com/SnowySteki/Vessil/issues) with your keyboard model, Windows version, and what worked or broke (including anything saved in `error.log`, if created).

<details>
<summary><strong>Building from Source</strong></summary>

### Prerequisites

- Rust (`rustc` / `cargo` with MSVC build tools on Windows)
- .NET 8 SDK (`Microsoft.DotNet.SDK.8`)
- Git

### Commands

```powershell
# Run formatting, Clippy (warnings as errors), unit tests, vial_core.dll, and WinUI 3 build
.\check.ps1

# Build and launch the WinUI 3 app locally
.\run-winui.ps1

# Build Release binary and run automated smoke test (virtual keyboard only)
.\smoke-test-release.ps1

# Build Release portable ZIP + SHA256SUMS.txt in dist\
.\package-windows.ps1
```

Inspect keyboards from the command line (safe, read-only):

```powershell
cargo run -p vial-cli -- inspect --mock
cargo run -p vial-cli -- list
cargo run -p vial-cli -- inspect --device 0
```

See [DECISIONS.md](DECISIONS.md) for architecture notes and technical choices.

### Project Layout

- `core/vial-core/` — USB HID communication, Vial/VIA protocol packets, LZMA decompression, KLE layout parser, keycode catalog, atomic `.vil` backups, and built-in virtual keyboard.
- `core/vial-ffi/` — Thin C-ABI wrapper (`vial_core.dll` + `include/vial_ffi.h`) returning UTF-8 JSON envelopes.
- `core/vial-cli/` — Command-line tool to list devices and inspect keyboards read-only.
- `ui-windows/VialNewUi.WinUi/` — Native Windows 11 WinUI 3 app (`Vessil.exe`).
- `assets/` — App logo assets (`Vessil.png`).
- `scripts/init-msvc.ps1` — Shared MSVC / Windows SDK locator used by the PowerShell build and test scripts.
- `smoke-test-release.ps1` / `package-windows.ps1` — Release verification and self-contained portable ZIP + SHA-256 packaging scripts.

</details>

## Credits & License

- Built for keyboards running [Vial](https://get.vial.today/) ([vial-kb/vial-gui](https://github.com/vial-kb/vial-gui)), [QMK](https://qmk.fm/), and [VIA](https://www.caniusevia.com/).
- Licensed under the **GNU General Public License v3.0 (GPL-3.0-or-later)** — see [LICENSE](LICENSE).
