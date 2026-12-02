//! Pure-Rust protocol definitions, hardware constants, and profile models
//! for the Fantech Kanata S Wireless (WG9S).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// USB Vendor ID for Fantech / Compx WG9S (`Fantech3554`).
pub const VENDOR_ID: u16 = 0x3554;
/// USB Product ID when connected via USB cable (`FantechF500`).
pub const MOUSE_WIRED_PID: u16 = 0xF500;
/// USB Product ID when connected via 2.4 GHz wireless dongle (`FantechF501`).
pub const DONGLE_WIRELESS_PID: u16 = 0xF501;

/// Target HID interface and device ID from official `Config.ini`.
pub const HID_INTERFACE_ID: i32 = 1;
pub const HID_DEVICE_ID: i32 = 5;

/// Sensor and MCU identifiers from `Config.ini` & Quick Start Guide.
pub const SENSOR_MODEL: &str = "PAW3311";
pub const MOUSE_MCU: &str = "BK2535";
pub const DONGLE_MCU: &str = "BK2481";
pub const MAX_IPS: u16 = 300;
pub const MAX_ACCEL_G: u8 = 35;
pub const BATTERY_CAPACITY_MAH: u16 = 300;
pub const BATTERY_LIFE_HOURS: u8 = 70;

/// DPI hardware limits for WG9S (PAW3311).
pub const DPI_MIN: u16 = 50;
pub const DPI_MAX: u16 = 12_000;
pub const DPI_STEP: u16 = 50;
pub const DEFAULT_DPI_STAGES: [u16; 6] = [400, 800, 1200, 2400, 3200, 6400];

/// Millivolt-to-percentage lookup table (22 points: 0%..=100% in 5% steps? 22 values from `BatteryParam`).
/// Source: `Config.ini` -> `BatteryParam=0,3050,3420,...,4110`.
pub const BATTERY_MV_CURVE: [u16; 22] = [
    0, 3050, 3420, 3480, 3540, 3600, 3660, 3720, 3760, 3800, 3840,
    3880, 3920, 3940, 3960, 3980, 4000, 4020, 4040, 4060, 4080, 4110,
];

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("DPI value {0} is out of range ({DPI_MIN}..={DPI_MAX})")]
    InvalidDpi(u16),
    #[error("Debounce time {0}ms is out of range (0..=20)")]
    InvalidDebounce(u8),
}

/// Polling / Report rate options supported by `DriverLib.REPORT_RATE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u16)]
pub enum ReportRate {
    Hz125 = 125,
    Hz250 = 250,
    Hz500 = 500,
    Hz1000 = 1000,
    Hz2000 = 2000,
    Hz4000 = 4000,
}

impl Default for ReportRate {
    fn default() -> Self {
        Self::Hz1000
    }
}

/// Lift-off Distance (LOD / `silenceHeight`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LodHeight {
    Mm0_7,
    Mm1_0,
    Mm2_0,
}

impl Default for LodHeight {
    fn default() -> Self {
        Self::Mm1_0
    }
}

/// Sensor power / performance mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SensorMode {
    LowPower,
    HighPerformance,
    Corded,
}

impl Default for SensorMode {
    fn default() -> Self {
        Self::HighPerformance
    }
}

/// USB command IDs observed in `DriverLib.UsbCommandID`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UsbCommandId {
    EncryptionData,
    PcDriverStatus,
    DeviceOnline,
    BatteryLevel,
    DongleEnterPair,
    GetPairState,
    WriteFlashData,
    ReadFlashData,
    ClearSetting,
    StatusChanged,
    SetDeviceVidPid,
    SetDeviceDescriptorString,
    EnterUsbUpdateMode,
    GetCurrentConfig,
    SetCurrentConfig,
    ReadCidMid,
    EnterMtkMode,
    ReadVersionId,
    Set4kDongleRgb,
    Get4kDongleRgbValue,
    SetLongRangeMode,
    GetLongRangeMode,
    WriteKbcIdMid,
    ReadKbcIdMid,
}

/// Battery telemetry reported by `DriverLib.BatteryStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryStatus {
    pub level_percent: u8,
    pub is_charging: bool,
    pub voltage_mv: u16,
}

impl BatteryStatus {
    /// Estimates battery percentage (0..=100) from millivolts using `BATTERY_MV_CURVE`.
    pub fn percent_from_mv(mv: u16) -> u8 {
        if mv <= BATTERY_MV_CURVE[1] {
            return 0;
        }
        let max_idx = BATTERY_MV_CURVE.len() - 1;
        if mv >= BATTERY_MV_CURVE[max_idx] {
            return 100;
        }
        // Linear interpolation across the 20 active segments (indices 1..=21 -> 0%..=100%).
        for i in 1..max_idx {
            let low = BATTERY_MV_CURVE[i];
            let high = BATTERY_MV_CURVE[i + 1];
            if mv >= low && mv <= high {
                let seg_start = ((i - 1) * 5) as f32;
                let frac = (mv - low) as f32 / (high - low).max(1) as f32;
                return (seg_start + frac * 5.0).round().clamp(0.0, 100.0) as u8;
            }
        }
        100
    }
}

/// Single DPI stage configuration (`DriverLib.DPIConfig`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiStage {
    pub x_dpi: u16,
    pub y_dpi: u16,
    pub rgb: [u8; 3],
}

impl DpiStage {
    pub fn new_uniform(dpi: u16, rgb: [u8; 3]) -> Result<Self, ProtocolError> {
        if !(DPI_MIN..=DPI_MAX).contains(&dpi) {
            return Err(ProtocolError::InvalidDpi(dpi));
        }
        Ok(Self {
            x_dpi: dpi,
            y_dpi: dpi,
            rgb,
        })
    }
}

/// LED lighting mode (`customComboBox_LEDMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LedMode {
    Off,
    RainbowMoving,
    SingleColor,
    RainbowFixed,
    Neon,
    RainbowFlicker,
    ColorfulFixed,
}

impl Default for LedMode {
    fn default() -> Self {
        Self::RainbowMoving
    }
}

/// Hardware sensor & general mouse settings (`DriverLib.MouseConfig`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseConfig {
    pub report_rate: ReportRate,
    pub active_dpi_index: u8,
    pub dpi_stages: Vec<DpiStage>,
    pub lod: LodHeight,
    pub debounce_ms: u8,
    pub sensor_mode: SensorMode,
    pub motion_sync: bool,
    pub angle_snapping: bool,
    pub ripple_control: bool,
    pub lights_off_when_moving: bool,
    pub sleep_time_sec: u16,
    pub led_mode: LedMode,
    pub led_brightness: u8,
    pub led_speed: u8,
    pub led_color: [u8; 3],
}

impl Default for MouseConfig {
    fn default() -> Self {
        let colors = [
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [255, 255, 0],
            [255, 128, 0],
            [255, 0, 255],
        ];
        let dpi_stages = DEFAULT_DPI_STAGES
            .iter()
            .zip(colors)
            .map(|(&dpi, rgb)| DpiStage {
                x_dpi: dpi,
                y_dpi: dpi,
                rgb,
            })
            .collect();

        Self {
            report_rate: ReportRate::Hz1000,
            active_dpi_index: 2, // 1200 DPI
            dpi_stages,
            lod: LodHeight::Mm1_0,
            debounce_ms: 12,
            sensor_mode: SensorMode::HighPerformance,
            motion_sync: false,
            angle_snapping: false,
            ripple_control: false,
            lights_off_when_moving: true,
            sleep_time_sec: 180,
            led_mode: LedMode::RainbowMoving,
            led_brightness: 100,
            led_speed: 3,
            led_color: [0, 255, 255],
        }
    }
}

/// Logical mouse button identifiers (`KeyParam1..6` + virtual actions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    DpiButton,
}

/// Action bound to a mouse button in a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum ButtonAction {
    Default,
    Disabled,
    Key { vk_code: u16 },
    DpiLoop,
    DpiUp,
    DpiDown,
    PollingRateSwitch,
    Macro { macro_id: String },
    ComboKey { keys: Vec<u16> },
    FireKey { times: u8, interval_ms: u8 },
}

/// Single step in a software or onboard macro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroStep {
    KeyDown { vk_code: u16 },
    KeyUp { vk_code: u16 },
    MouseDown { button: MouseButton },
    MouseUp { button: MouseButton },
    DelayMs(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroRepeatMode {
    Times(u32),
    WhilePressed,
    ToggleUntilPressed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroDefinition {
    pub id: String,
    pub name: String,
    pub repeat: MacroRepeatMode,
    pub steps: Vec<MacroStep>,
}

/// A complete Razer-style profile (stored in RAM/disk for <1ms switching,
/// with optional background sync to mouse hardware).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Optional executable names (e.g. `["VALORANT-Win64-Shipping.exe"]`) for auto-switching.
    pub linked_apps: Vec<String>,
    #[serde(default = "default_true")]
    pub remap_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_switch_enabled: bool,
    pub mouse: MouseConfig,
    pub bindings: Vec<(MouseButton, ButtonAction)>,
    pub macros: Vec<MacroDefinition>,
}

fn default_true() -> bool {
    true
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            name: "Default".to_string(),
            linked_apps: Vec::new(),
            remap_enabled: true,
            auto_switch_enabled: true,
            mouse: MouseConfig::default(),
            bindings: Vec::new(),
            macros: Vec::new(),
        }
    }
}

/// Exact PAW3311 DPI register codes for `50..=10000` DPI (step 50, 200 entries)
/// extracted from `driver_sensor.h` (`SENSOR_3311_DPI_*`).
pub const PAW3311_DPI_CODES: [u8; 200] = [
    0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x08, 0x09, 0x0A, 0x0B, // 50..=500
    0x0C, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x15, 0x16, 0x17, // 550..=1000
    0x18, 0x19, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x22, 0x23, // 1050..=1500
    0x24, 0x25, 0x26, 0x27, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2F, // 1550..=2000
    0x30, 0x31, 0x32, 0x33, 0x34, 0x36, 0x37, 0x38, 0x39, 0x3A, // 2050..=2500
    0x3B, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x43, 0x44, 0x45, 0x46, // 2550..=3000
    0x47, 0x48, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x51, 0x52, // 3050..=3500
    0x53, 0x54, 0x55, 0x57, 0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5E, // 3550..=4000
    0x5F, 0x60, 0x61, 0x62, 0x63, 0x65, 0x66, 0x67, 0x68, 0x69, // 4050..=4500
    0x6B, 0x6C, 0x6D, 0x6E, 0x6F, 0x70, 0x72, 0x73, 0x74, 0x75, // 4550..=5000
    0x76, 0x77, 0x79, 0x7A, 0x7B, 0x7C, 0x7D, 0x7F, 0x80, 0x81, // 5050..=5500
    0x82, 0x83, 0x84, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x8B, 0x8D, // 5550..=6000
    0x8E, 0x8F, 0x90, 0x91, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, // 6050..=6500
    0x9A, 0x9B, 0x9C, 0x9D, 0x9E, 0x9F, 0xA1, 0xA2, 0xA3, 0xA4, // 6550..=7000
    0xA5, 0xA7, 0xA8, 0xA9, 0xAA, 0xAB, 0xAC, 0xAE, 0xAF, 0xB0, // 7050..=7500
    0xB1, 0xB2, 0xB3, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBB, 0xBC, // 7550..=8000
    0xBD, 0xBE, 0xBF, 0xC0, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, // 8050..=8500
    0xC9, 0xCA, 0xCB, 0xCC, 0xCD, 0xCF, 0xD0, 0xD1, 0xD2, 0xD3, // 8550..=9000
    0xD4, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xDB, 0xDD, 0xDE, 0xDF, // 9050..=9500
    0xE0, 0xE1, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xEA, 0xEB, // 9550..=10000
];

/// Encodes a DPI value (`50..=12000`) into `(register_code, high_dpi_flag)` for PAW3311.
pub fn encode_paw3311_dpi(dpi: u16) -> Result<(u8, u8), ProtocolError> {
    if !(DPI_MIN..=DPI_MAX).contains(&dpi) {
        return Err(ProtocolError::InvalidDpi(dpi));
    }
    if dpi <= 10_000 {
        let idx = ((dpi / 50).saturating_sub(1) as usize).min(PAW3311_DPI_CODES.len() - 1);
        Ok((PAW3311_DPI_CODES[idx], 0x00))
    } else {
        let half = (dpi / 2).clamp(50, 10_000);
        let idx = ((half / 50).saturating_sub(1) as usize).min(PAW3311_DPI_CODES.len() - 1);
        Ok((PAW3311_DPI_CODES[idx], 0x22))
    }
}

/// Compx/WG9S 8-bit checksum: `0x55 - (sum of bytes)`.
pub fn hid_checksum(bytes: &[u8]) -> u8 {
    let sum = bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    0x55u8.wrapping_sub(sum)
}

/// Builds a 17-byte WG9S HID command packet (`Report ID 0x08`).
pub fn build_hid_packet(cmd: u8, addr: u16, data: &[u8]) -> [u8; 17] {
    let mut pkt = [0u8; 17];
    pkt[0] = 0x08;
    pkt[1] = cmd;
    pkt[2] = 0x00;
    pkt[3] = (addr >> 8) as u8;
    pkt[4] = (addr & 0xFF) as u8;
    let len = data.len().min(10);
    pkt[5] = len as u8;
    pkt[6..6 + len].copy_from_slice(&data[..len]);
    pkt[16] = hid_checksum(&pkt[..16]);
    pkt
}

/// Builds the 17-byte HID packet to query battery level (`UsbCommandID::BatteryLevel = 0x04`).
pub fn build_read_battery_packet() -> [u8; 17] {
    build_hid_packet(0x04, 0, &[])
}

/// Parses a 17-byte response to `BatteryLevel` (`0x04`).
pub fn parse_battery_response(resp: &[u8]) -> Option<BatteryStatus> {
    if resp.len() < 17 || resp[0] != 0x08 || resp[1] != 0x04 {
        return None;
    }
    let raw_pct = resp[6];
    let is_charging = resp[7] != 0;
    let voltage_mv = u16::from_be_bytes([resp[8], resp[9]]);
    let level_percent = if voltage_mv > 0 {
        BatteryStatus::percent_from_mv(voltage_mv)
    } else {
        raw_pct.min(100)
    };
    Some(BatteryStatus {
        level_percent,
        is_charging,
        voltage_mv,
    })
}

/// Builds the sequence of 17-byte `WriteFlashData` (`0x07`) packets to apply `MouseConfig`.
pub fn build_write_mouse_config_packets(cfg: &MouseConfig) -> Result<Vec<[u8; 17]>, ProtocolError> {
    if cfg.debounce_ms > 20 {
        return Err(ProtocolError::InvalidDebounce(cfg.debounce_ms));
    }
    let mut pkts = Vec::new();

    let mut push_byte = |addr: u16, val: u8| {
        pkts.push(build_hid_packet(0x07, addr, &[val, hid_checksum(&[val])]));
    };

    let rate_ms = match cfg.report_rate {
        ReportRate::Hz1000 => 1,
        ReportRate::Hz500 => 2,
        ReportRate::Hz250 => 4,
        ReportRate::Hz125 => 8,
        ReportRate::Hz2000 | ReportRate::Hz4000 => 1,
    };
    push_byte(0x0000, rate_ms);

    let stage_count = (cfg.dpi_stages.len() as u8).clamp(1, 8);
    push_byte(0x0002, stage_count);

    let active_idx = cfg.active_dpi_index.min(stage_count.saturating_sub(1));
    push_byte(0x0004, active_idx);

    push_byte(0x00A9, cfg.debounce_ms);

    let mode_val = match cfg.sensor_mode {
        SensorMode::LowPower => 0,
        SensorMode::HighPerformance => 1,
        SensorMode::Corded => 2,
    };
    push_byte(0x00AB, mode_val);
    push_byte(0x00AD, u8::from(cfg.angle_snapping));
    push_byte(0x00AF, u8::from(cfg.ripple_control));

    for (i, st) in cfg.dpi_stages.iter().take(8).enumerate() {
        let (cx, fx) = encode_paw3311_dpi(st.x_dpi)?;
        let (cy, _fy) = encode_paw3311_dpi(st.y_dpi)?;
        let payload = [cx, cy, fx];
        let chk = hid_checksum(&payload);
        pkts.push(build_hid_packet(
            0x07,
            0x000C + (i as u16) * 4,
            &[cx, cy, fx, chk],
        ));
    }

    // Ensure hardware side buttons (Key 3 = Back/Mouse4 at 0x006C, Key 4 = Forward/Mouse5 at 0x0070)
    // emit standard XBUTTON1/XBUTTON2 so the WH_MOUSE_LL remap engine has full control.
    let back_hw = [0x01, 0x08, 0x00];
    pkts.push(build_hid_packet(
        0x07,
        0x006C,
        &[back_hw[0], back_hw[1], back_hw[2], hid_checksum(&back_hw)],
    ));
    let fwd_hw = [0x01, 0x10, 0x00];
    pkts.push(build_hid_packet(
        0x07,
        0x0070,
        &[fwd_hw[0], fwd_hw[1], fwd_hw[2], hid_checksum(&fwd_hw)],
    ));

    Ok(pkts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_curve_bounds() {
        assert_eq!(BatteryStatus::percent_from_mv(0), 0);
        assert_eq!(BatteryStatus::percent_from_mv(3050), 0);
        assert_eq!(BatteryStatus::percent_from_mv(4110), 100);
        assert_eq!(BatteryStatus::percent_from_mv(4200), 100);
        let mid = BatteryStatus::percent_from_mv(3840);
        assert!((40..=55).contains(&mid), "unexpected mid level: {mid}");
    }

    #[test]
    fn dpi_validation() {
        assert!(DpiStage::new_uniform(800, [255, 0, 0]).is_ok());
        assert!(DpiStage::new_uniform(25, [0, 0, 0]).is_err());
        assert!(DpiStage::new_uniform(16000, [0, 0, 0]).is_err());
    }

    #[test]
    fn paw3311_dpi_and_packet_encoding() {
        assert_eq!(encode_paw3311_dpi(400).unwrap(), (0x09, 0x00));
        assert_eq!(encode_paw3311_dpi(800).unwrap(), (0x12, 0x00));
        assert_eq!(encode_paw3311_dpi(1200).unwrap(), (0x1C, 0x00));
        assert_eq!(encode_paw3311_dpi(12000).unwrap(), (0x8D, 0x22));

        let bat = build_read_battery_packet();
        assert_eq!(bat[0], 0x08);
        assert_eq!(bat[1], 0x04);
        assert_eq!(bat[16], hid_checksum(&bat[..16]));

        let pkts = build_write_mouse_config_packets(&MouseConfig::default()).unwrap();
        assert!(pkts.len() >= 13);
        assert_eq!(pkts[0][0], 0x08);
        assert_eq!(pkts[0][1], 0x07);
    }
}
