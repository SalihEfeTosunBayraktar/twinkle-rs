# twinkle-rs

A lightweight, native Rust rewrite of Windows display brightness and contrast tray control — built with pure Win32, Direct2D, DirectWrite, WMI, and DXVA2 (DDC/CI). Zero Electron, zero WebView2, single standalone ~1.6 MB executable.

## Why `twinkle-rs`?

Designed to permanently fix two chronic reliability issues on Windows laptops paired with external monitors:

1. **Missing internal laptop display:** Normalizes Win32 `DisplayConfig` paths and WMI `WmiMonitorBrightness.InstanceName` identifiers (handling casing, GUID suffixes, and `_0` endings), writes `WmiSetBrightness` with proper `VT_I4`/`VT_UI1` COM automation types, preserves unmatched active WMI panels, and falls back to `\\.\LCD` IOCTL when needed.
2. **External DDC/CI monitor dropouts:** Never caches stale `PHYSICAL_MONITOR` handles across sleep or hotplug events — opens fresh RAII-guarded handles per operation, retries transient I2C failures with exponential backoff and per-monitor rate limiting, falls back between VCP `0x10`/`0x12` and high-level DXVA2 APIs, and auto-recovers via a hidden top-level `WM_DISPLAYCHANGE` / `WM_POWERBROADCAST` / `WM_DEVICECHANGE` watcher.

## Features

- **Native Windows 11 Flyout:** Rounded DWM window anchored above the taskbar with `Segoe Fluent Icons` (automatic `Segoe MDL2 Assets` fallback on Windows 10), hover tooltips, light/dark/system themes, and full keyboard navigation.
- **Linked & Unlinked Modes:** Control all monitors together or adjust each display independently.
- **Expandable DDC/CI Contrast:** Per-monitor collapsible contrast slider (VCP `0x12`) shown only on monitors that support contrast.
- **Tray Icon Scroll Control:** Hover over the system tray icon and use the mouse wheel to adjust brightness directly (lock-free zero-IPC hook + delta coalescing):
  - **Scroll:** Adjust active target (default: all displays).
  - **Middle-click tray icon:** Cycle active target (`All Displays -> Monitor 1 -> Monitor 2 -> ...`) with live tooltip feedback.
  - **`Ctrl + 1..9` + Scroll:** Directly step a specific monitor regardless of link state.
- **Time-of-Day Schedules:** Direct text input (`HH:MM` and `%`, supports compact input like `0830` -> `08:30`) with automatic midnight wrap-around that never fights manual slider changes.
- **Windows Autostart:** Synced with `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` on startup.
- **Portable Single `.exe`:** All defaults (`config/app.toml`, `config/theme.toml`, TR/EN locales) are embedded; user settings persist in `%APPDATA%\twinkle-rs\settings.json`.

## Download & Usage

Download `twinkle-rs.exe` from the [Releases](../../releases) page and run it from any folder — no installer or extra DLLs required.

- **Left-click tray icon:** Open/close brightness flyout.
- **Right-click tray icon:** Context menu (Open, Refresh, Link/Unlink, Settings, Quit).
- **Middle-click tray icon:** Cycle scroll target monitor.
- **CLI hardware probe (debug/piped):** `twinkle-rs.exe --probe` prints detected monitors, backends, brightness, and contrast as JSON.

## Build from Source

Requires Windows 10/11 and Rust (MSVC toolchain):

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

The standalone executable is written to `target\release\twinkle-rs.exe`.

## Architecture

```text
src/
  model/     # Domain models (MonitorInfo, BrightnessLevel, UserSettings, AppError)
  config/    # Embedded TOML defaults + optional disk overrides (app, theme, TR/EN locales)
  ports.rs   # Dependency-injected traits (DisplayBackend, SettingsRepository, AutostartGateway, Clock)
  backend/   # Win32 DisplayConfig, COM WMI, LCD IOCTL, DXVA2 DDC/CI, hotplug/power watcher
  service/   # BrightnessCoordinator, TimeOfDayScheduler, WindowsAutostartGateway, FileSettingsRepository
  ui/        # Win32 flyout, Direct2D1/DirectWrite renderer, Fluent icons, tray wheel hook, async worker
```

## License

[MIT](LICENSE)
