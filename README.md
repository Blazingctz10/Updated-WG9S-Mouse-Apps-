# Fantech Kanata S Wireless (WG9S) — Rust Controller

A lightweight, low-latency Rust + Tauri v2 controller for the **Fantech Kanata S Wireless (WG9S)** gaming mouse (`VID 0x3554`, Wired `PID 0xF500`, 2.4GHz Wireless Dongle `PID 0xF501`, PixArt `PAW3311`).

## Features

- **Direct USB HID Control (`wg9s-hid` + `wg9s-protocol`)**:
  - 17-byte `Report ID 0x08` protocol with `0x55 - sum` checksum
  - Live **Battery** percentage, charging state, and voltage (mV) readout
  - Hardware **DPI** (`50–12000` via PAW3311 register table), **Polling Rate** (`125–1000 Hz`), **Debounce** (`0–20 ms`), **Sensor Mode** (`LowPower` / `HighPerformance` / `Corded`), **Angle Snapping**, and **Ripple Control**
- **Low-Latency Profile & Macro Engine (`wg9s-daemon`)**:
  - In-memory `ProfileManager` (`<1ms` switching) with JSON persistence
  - **Auto-Switch** profiles based on active Windows foreground `.exe`
  - **Side Button Remap** (`Mouse4` / `Mouse5` -> keyboard key, combo, disabled, or macro) via Win32 `WH_MOUSE_LL` hook
  - **Fast Macros** via Win32 `SendInput`
- **Desktop App & System Tray (`apps/desktop`)**:
  - Tauri v2 UI (`apps/desktop/ui/`)
  - **Left-click** system tray icon to cycle profiles (auto-syncs DPI & remaps); **Right-click** for `Show Window` / `Quit`

## Workspace Structure

- `crates/wg9s-protocol` — Hardware constants, PAW3311 DPI table, 17-byte HID packet builders/parsers, profile & macro models
- `crates/wg9s-hid` — `hidapi` device scanner, battery reader, and hardware config writer
- `crates/wg9s-daemon` — `ProfileManager`, Win32 foreground watcher, `SendInput` macro runner, `WH_MOUSE_LL` side-button remap hook
- `apps/desktop` — Tauri v2 desktop application and frontend UI

## Build & Run (Windows)

```powershell
# If your workspace path contains spaces, set CARGO_TARGET_DIR to a space-free path for windres:
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\wg9s-target"

cargo test --workspace
cargo run -p wg9s-desktop
```
