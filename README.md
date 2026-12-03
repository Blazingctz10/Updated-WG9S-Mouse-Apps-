<div align="center">

# FK9S Fantech — Precision Mouse Utility

**Low-latency Rust + Tauri v2 controller for the Fantech Kanata S Wireless (WG9S)**
*By **Gemini&ZLRFT***

![Rust](https://img.shields.io/badge/Rust-2021-orange?style=flat-square&logo=rust)
![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri)
![Platform](https://img.shields.io/badge/Platform-Windows-0078D6?style=flat-square&logo=windows)
![Sensor](https://img.shields.io/badge/Sensor-PixArt%20PAW3311-DC2626?style=flat-square)

</div>

---

## Overview

**FK9S Fantech** is a lightweight, native-speed desktop utility built to replace bulky vendor software for the **Fantech Kanata S Wireless (WG9S)**. Designed with the **Kuro** obsidian-and-crimson design system, it unifies hardware HID configuration, instant `<1ms` profile switching, Win32 input remapping, and system tray controls into a single cohesive hub.

## Key Features

- **Direct 17-Byte USB HID Protocol (`wg9s-hid`)**
  - Live **Battery** percentage, charging state, and millivolt (`mV`) telemetry
  - Hardware **DPI** (`50–12,000 DPI` via exact `PAW3311` register table), **Polling Rate** (`125–1,000 Hz`), **Debounce** (`0–20 ms`), **Sensor Mode** (`Low Power` / `High Performance` / `Corded`), **Angle Snapping**, and **Ripple Control**
  - Automatic hardware flash reset for side buttons (`0x006C` / `0x0070`) so software remaps take full control
- **Unified Profile Hub (`wg9s-daemon`)**
  - Every setting—sensor config, DPI stages, button bindings, `Side Remap`, `Auto-Switch`, and linked `.exe` apps—lives inside each **Profile**
  - Persists active profile across restarts with explicit **Save & Apply**, **Rename**, **Discard**, and **Delete** confirmation
  - **Auto-Switch** profiles automatically when your foreground Windows `.exe` changes
- **Low-Latency Button Remap & Tray Switcher**
  - Win32 `WH_MOUSE_LL` hook remaps **Middle Click (`M3`)**, **Mouse4 (`M4`)**, and **Mouse5 (`M5`)** per profile
  - **Left-click** the taskbar system tray icon to cycle profiles on the fly; **Right-click** for `Show Window` / `Quit`

## Architecture

```mermaid
flowchart LR
    UI["FK9S Desktop UI\n(Tauri v2 · Kuro Theme)"] --> Daemon["wg9s-daemon\nProfileManager · WH_MOUSE_LL · SendInput"]
    UI --> HID["wg9s-hid\nhidapi Transport (0xFF02 / 0xFF03 / 0xFF04)"]
    Daemon --> Proto["wg9s-protocol\nPAW3311 DPI · 17-Byte Packets · Battery Curve"]
    HID --> Proto
    HID --> Mouse["WG9S Hardware\nVID 0x3554 · PID 0xF500 / 0xF501"]
```

## Hardware & Protocol Reference

| Property | Specification |
| :--- | :--- |
| **USB Vendor / Product ID** | `VID 0x3554` · Wired `PID 0xF500` · 2.4GHz Dongle `PID 0xF501` |
| **Target HID Interface** | `Interface 1` (Vendor Usage Pages `0xFF02`, `0xFF03`, `0xFF04`) |
| **Sensor & Limits** | PixArt `PAW3311` · `50–12,000 DPI` · `300 IPS` · `35G` · `1,000 Hz` |
| **MCU** | Mouse `BK2535` · Dongle `BK2481` |
| **Battery** | `300 mAh` (±70h) · `3050 mV` (0%) to `4110 mV` (100%) |
| **HID Packet Format** | 17-byte (`Report ID 0x08`, `Cmd`, `0x00`, `Addr BE`, `Len`, `Data[..10]`, `0x55 - sum`) |

## Workspace Structure

| Crate / App | Responsibility |
| :--- | :--- |
| [`crates/wg9s-protocol`](crates/wg9s-protocol) | Hardware constants, `PAW3311` DPI lookup table, 17-byte HID packet builders/parsers, `Profile` & `MacroDefinition` models |
| [`crates/wg9s-hid`](crates/wg9s-hid) | `hidapi` device scanner, live battery reader, and hardware flash config writer |
| [`crates/wg9s-daemon`](crates/wg9s-daemon) | `ProfileManager` with JSON persistence, Win32 foreground `.exe` watcher, `SendInput` macro runner, and `WH_MOUSE_LL` remap hook |
| [`apps/desktop`](apps/desktop) | Tauri v2 desktop application, system tray integration, and Kuro UI |

## Build & Run (Windows)

If your workspace path contains spaces (e.g. `D:\File Magang\...`), set `CARGO_TARGET_DIR` to a space-free path so MinGW `windres` succeeds:

```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\wg9s-target"

cargo test --workspace
cargo run -p wg9s-desktop
```

## Packaging (Windows Installer & Portable `.exe`)

### Prerequisites
```powershell
cargo install tauri-cli --locked
scoop install nsis
```

### Build NSIS Installer (`Setup.exe`)
```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\wg9s-target"
cd apps\desktop\src-tauri
cargo tauri build --bundles nsis
```
Output installer: `%LOCALAPPDATA%\wg9s-target\release\bundle\nsis\FK9S Fantech_0.1.0_x64-setup.exe`

### Build Portable Standalone `.exe`
```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\wg9s-target"
cargo build --release -p wg9s-desktop
```
> **Note (MinGW):** Keep `WebView2Loader.dll` in the same folder as the portable `.exe`. The NSIS installer bundles it automatically.
