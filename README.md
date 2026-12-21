<div align="center">

<img src="assets/logo.png" alt="RustyTwinkles logo" width="96" height="96" />

<h1>RustyTwinkles</h1>

<p>
  <strong>Native Rust brightness &amp; contrast tray controller for Windows 10/11.</strong><br />
  Permanently fixes missing laptop displays and external DDC/CI dropouts in a single ~1.6 MB portable <code>.exe</code>.
</p>

<p>
  <a href="https://github.com/SalihEfeTosunBayraktar/RustyTwinkles/releases/latest"><img src="https://img.shields.io/badge/release-v0.1.7-4CC2FF?style=flat-square" alt="Release v0.1.7" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0067C0?style=flat-square" alt="Windows 10 / 11" />
  <img src="https://img.shields.io/badge/size-~1.6%20MB-2ea043?style=flat-square" alt="Size ~1.6 MB" />
  <img src="https://img.shields.io/badge/built%20with-Rust-dea584?style=flat-square" alt="Built with Rust" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8b949e?style=flat-square" alt="MIT License" /></a>
  <a href="https://rustyard.store/apps/twinkle-rs/"><img src="https://rustyard.store/badge.svg" alt="Listed on Rustyard"></a>
</p>

<p>
  <strong>English</strong> &middot; <a href="README.tr.md">Türkçe</a>
</p>

<p>
  <a href="https://github.com/SalihEfeTosunBayraktar/RustyTwinkles/releases/latest">
    <img src="https://img.shields.io/badge/Download-RustyTwinkles.exe%20(v0.1.7)-0067C0?style=for-the-badge" alt="Download RustyTwinkles.exe (v0.1.7)" />
  </a>
</p>

</div>

<p align="center">
  A native Rust rewrite of <a href="https://github.com/xanderfrangos/twinkle-tray">Twinkle Tray</a> by Xander Frangos. See <a href="NOTICE.md">NOTICE</a>.
</p>

---

## Screenshots

<table align="center">
  <tr>
    <td align="center" valign="top">
      <img src="assets/screenshots/main-dark.png" alt="Main Panel (Dark)" width="320" /><br />
      <sub><strong>Main Panel (Dark)</strong> &mdash; Dual WMI + DDC/CI displays</sub>
    </td>
    <td align="center" valign="top">
      <img src="assets/screenshots/main-light.png" alt="Light Theme" width="320" /><br />
      <sub><strong>Light Theme</strong> &mdash; Native Windows 11 Light / Dark / System</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top">
      <img src="assets/screenshots/contrast-dark.png" alt="Expandable DDC/CI Contrast" width="320" /><br />
      <sub><strong>Expandable DDC/CI Contrast</strong> &mdash; Per-monitor VCP 0x12 &amp; tooltips</sub>
    </td>
    <td align="center" valign="top">
      <img src="assets/screenshots/settings-dark.png" alt="Settings window" width="320" /><br />
      <sub><strong>Settings Window</strong> &mdash; Windows 11 style categories: General, Schedule, Presets, App profiles, Idle dimming</sub>
    </td>
  </tr>
</table>

---

## Why `RustyTwinkles`?

Most Windows brightness tools break on hybrid laptop + external monitor setups: the built-in laptop panel disappears from the list, or external DDC/CI monitors stop responding after sleep or dock reconnects. `RustyTwinkles` is built from scratch in pure Rust + Win32 to solve both reliably:

- **Internal laptop panels (WMI + LCD IOCTL):** Normalizes `DisplayConfig` paths and `WmiMonitorBrightness.InstanceName` IDs, uses strict `VT_I4`/`VT_UI1` COM automation types for `WmiSetBrightness`, keeps unmatched active panels controllable, and falls back to `\\.\LCD` IOCTL.
- **External monitors (DDC/CI):** Opens fresh RAII-guarded `PHYSICAL_MONITOR` handles per call (never caching stale handles across sleep), retries transient I2C errors with exponential backoff and rate limiting, and auto-recovers on `WM_DISPLAYCHANGE`, `WM_POWERBROADCAST`, and `WM_DEVICECHANGE`.

| Feature | Twinkle Tray (Electron) | `RustyTwinkles` (Native Rust) |
| :--- | :--- | :--- |
| **Memory / Footprint** | ~150 MB RAM &middot; ~200 MB install | **~5 MB RAM &middot; ~1.6 MB single `.exe`** |
| **UI Rendering** | Electron / Chromium | **Win32 + Direct2D1 + DirectWrite** |
| **Laptop WMI Detection** | Can miss panels on ID mismatch | **Normalized DisplayConfig + WMI + `\\.\LCD` fallback** |
| **DDC/CI Wake / Hotplug** | Stale handles after sleep/reconnect | **Fresh RAII handles + backoff retry + live watcher** |
| **Contrast Control** | Global / limited | **Expandable per-monitor DDC/CI contrast (`0x12`)** |
| **Tray Scroll** | Basic global scroll | **Lock-free hook, middle-click cycle, `Ctrl+1..9 + Scroll`** |
| **Time-of-Day Schedules** | Yes | **Direct `HH:MM` + `%` rules (never fights manual edits)** |

---

## Controls & Shortcuts

| Input | Action |
| :--- | :--- |
| **Left-click tray icon** | Open or close the brightness flyout |
| **Right-click tray icon** | Context menu (Open, Refresh, Link/Unlink, Settings, Quit) |
| **Middle-click tray icon** | Cycle scroll target (`All Displays -> Monitor 1 -> Monitor 2 -> ...`) |
| **Scroll over tray icon** | Step brightness of the active target without opening the flyout |
| **`Ctrl + 1..9` + Scroll** | Directly step a specific monitor regardless of link mode |
| **Keyboard (`Tab`, Arrows, `Esc`)** | Full keyboard navigation across sliders, buttons, and schedule inputs |

---

## Quick Start

1. Download **`RustyTwinkles.exe`** from the [Latest Release](https://github.com/SalihEfeTosunBayraktar/RustyTwinkles/releases/latest).
2. Run it from any folder &mdash; no installer, runtime, or external DLLs required.
3. Optional: enable **Start automatically with Windows** inside Settings (`HKCU\...\Run`). Settings persist in `%APPDATA%\RustyTwinkles\settings.json`.
   Upgrading from `twinkle-rs`: settings and the autostart entry are migrated automatically on first start (the old folder is left untouched).
4. Optional CLI hardware probe:

```powershell
.\RustyTwinkles.exe --probe
```

---

## Build from Source

Requires Windows 10/11 and Rust (MSVC toolchain):

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Output binary: `target\release\RustyTwinkles.exe`

---

## Architecture

```text
src/
  model/     # Domain types (MonitorInfo, BrightnessLevel, UserSettings, AppError)
  config/    # Embedded TOML defaults + optional disk overrides (app, theme, EN/TR locales)
  ports.rs   # Dependency-injected traits (DisplayBackend, SettingsRepository, AutostartGateway, Clock)
  backend/   # Win32 DisplayConfig, COM WMI, LCD IOCTL, DXVA2 DDC/CI, power/hotplug watcher
  service/   # BrightnessCoordinator, TimeOfDayScheduler, WindowsAutostartGateway, FileSettingsRepository
  ui/        # Win32 flyout, Direct2D1/DirectWrite renderer, Fluent icons, tray wheel hook, async worker
```

## Credits

- [Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray) by Xander Frangos (MIT). The idea and the user-facing behaviour of RustyTwinkles come from this project. If you like it, please star the original.
- Preset glyphs are from [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) by Microsoft (MIT).

## License

Licensed under the [MIT License](LICENSE).
