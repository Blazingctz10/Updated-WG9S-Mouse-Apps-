# Fantech Kanata S Wireless (WG9S) — Rust Controller

## Hardware & Protocol Summary (from official `V1.0.0.42` installer & QSG)
- **VID**: `0x3554`
- **Wired Mouse PID**: `0xF500` | **2.4GHz Wireless Dongle PID**: `0xF501`
- **Target HID Interface**: `Interface 1` (Vendor Usage Pages `0xFF02`, `0xFF03`, `0xFF04`)
- **Connectivity**: Wired USB-C + StrikeSpeed 2.4GHz Wireless (no Bluetooth)
- **Buttons**: 6 physical controls (Left, Right, Scroll Wheel/Middle, DPI Button, Forward/Mouse5, Back/Mouse4)
- **Sensor**: PixArt `PAW3311` (DPI `50–12000`, `300 IPS`, `35G`, Polling Rate `125–1000 Hz`, Debounce `0–20 ms`, Sensor Modes `LP`/`HP`/`Corded`, `Angle Snapping`, `Ripple Control`; **no** LOD calibration, **no** Motion Sync, **no** RGB LED bar)
- **MCU**: Mouse `BK2535`, Dongle `BK2481`
- **Battery**: `300 mAh` (±70h), Curve `3050 mV` (0%) to `4110 mV` (100%)

## Workspace Architecture
- `crates/wg9s-protocol` — Hardware constants, battery curve, `MouseConfig`, `Profile`, `MacroDefinition`, `ButtonAction`
- `crates/wg9s-hid` — `hidapi` scanner, `probe_vendor_hid`, and `examples/scan.rs`
- `crates/wg9s-daemon` — In-memory `ProfileManager` (<1ms switch), JSON persistence, Win32 foreground app watcher (`foreground_exe_name`), Win32 `SendInput` macro runner (`execute_macro`), Win32 `WH_MOUSE_LL` side-button remap hook (`mouse_hook`)
- `apps/desktop` — Tauri v2 desktop app + HTML/CSS/JS UI (`apps/desktop/ui/`) with Side Button Remap controls

## Build & Run (Windows MinGW)
Because `D:\File Magang` contains a space, `windres` needs `CARGO_TARGET_DIR` in a space-free path:
```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\scoop\apps\mingw\current\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\wg9s-target"
cargo run -p wg9s-desktop
```

## Completed Tasks
1. Verified Fantech WG9S Quick Start Guide (`Kanata_S_Wireless_WG9S_QSG_24062402.pdf`): 6 buttons (Left, Right, Middle, DPI, Forward, Back), Wired + 2.4GHz StrikeSpeed Wireless (no Bluetooth), PAW3311 (300 IPS, 35G, 1000 Hz), 300 mAh (±70h), no RGB LED bar.
2. Implemented **Button Remap** (`Middle`, `Mouse4`, `Mouse5` -> keyboard key, combo, disabled, or macro) via Win32 `WH_MOUSE_LL` hook in `wg9s-daemon` (`mouse_hook.rs`).
3. Reverse-engineered the 17-byte HID protocol (`Report ID 0x08`, `0x55 - sum` checksum, PAW3311 DPI table, Flash offsets) from `hidusb.dll` inside `Mouse Drive Beta.exe`, and implemented `read_battery` + `apply_mouse_config` in `wg9s-hid`.
4. Built **FK9S Fantech** UI using the **Kuro** design system (220px left rail, hardware SVG stage, unified per-profile settings, persistent active profile, Rename/Delete/Save confirmation, and tray left-click preset cycling).

## Next Tasks
1. Add optional onboard macro/UI editor and release installer packaging (`cargo tauri build`).
