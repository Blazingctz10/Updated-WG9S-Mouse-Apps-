//! USB HID transport layer for Fantech Kanata S Wireless (WG9S).

use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use wg9s_protocol::{
    build_read_battery_packet, build_write_mouse_config_packets, parse_battery_response,
    BatteryStatus, MouseConfig, ProtocolError, DONGLE_WIRELESS_PID, HID_INTERFACE_ID,
    MOUSE_WIRED_PID, VENDOR_ID,
};

#[derive(Debug, Error)]
pub enum HidError {
    #[error("HID API initialization failed: {0}")]
    Api(#[from] hidapi::HidError),
    #[error("WG9S mouse or wireless dongle not found (VID 0x{VENDOR_ID:04X})")]
    DeviceNotFound,
    #[error("Protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("No vendor HID endpoint accepted the command")]
    CommandFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionMode {
    Wired,
    WirelessDongle,
    Disconnected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredInterface {
    pub path: String,
    pub product_id: u16,
    pub interface_number: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub product_string: Option<String>,
    pub mode: ConnectionMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceState {
    pub mode: ConnectionMode,
    pub battery: Option<BatteryStatus>,
    pub interfaces: Vec<DiscoveredInterface>,
}

/// Scans the system for connected WG9S wired or 2.4GHz dongle HID interfaces.
pub fn scan_wg9s_interfaces() -> Result<Vec<DiscoveredInterface>, HidError> {
    let api = HidApi::new()?;
    let mut found = Vec::new();

    for info in api.device_list() {
        if info.vendor_id() != VENDOR_ID {
            continue;
        }
        let pid = info.product_id();
        let mode = match pid {
            MOUSE_WIRED_PID => ConnectionMode::Wired,
            DONGLE_WIRELESS_PID => ConnectionMode::WirelessDongle,
            _ => continue,
        };

        found.push(DiscoveredInterface {
            path: info.path().to_string_lossy().into_owned(),
            product_id: pid,
            interface_number: info.interface_number(),
            usage_page: info.usage_page(),
            usage: info.usage(),
            product_string: info.product_string().map(str::to_string),
            mode,
        });
    }

    Ok(found)
}

/// Returns the primary configuration interface (`Interfaceid=1` from `Config.ini`).
pub fn find_config_interface() -> Result<DiscoveredInterface, HidError> {
    let interfaces = scan_wg9s_interfaces()?;
    interfaces
        .iter()
        .find(|i| i.interface_number == HID_INTERFACE_ID)
        .cloned()
        .or_else(|| interfaces.into_iter().next())
        .ok_or(HidError::DeviceNotFound)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidEndpointProbe {
    pub usage_page: u16,
    pub usage: u16,
    pub opened: bool,
    pub error: Option<String>,
    pub bytes_read: usize,
    pub sample_hex: String,
}

/// Opens WG9S vendor-defined HID interfaces (`usage_page >= 0xFF00`) and performs
/// a short non-blocking read to verify live app-to-mouse HID communication.
pub fn probe_vendor_hid(timeout_ms: i32) -> Result<Vec<HidEndpointProbe>, HidError> {
    let api = HidApi::new()?;
    let mut results = Vec::new();

    for info in api.device_list() {
        if info.vendor_id() != VENDOR_ID {
            continue;
        }
        let pid = info.product_id();
        if pid != MOUSE_WIRED_PID && pid != DONGLE_WIRELESS_PID {
            continue;
        }
        if info.usage_page() < 0xFF00 {
            continue;
        }

        let mut buf = [0u8; 64];
        match info.open_device(&api) {
            Ok(dev) => match dev.read_timeout(&mut buf, timeout_ms) {
                Ok(n) => {
                    let hex = buf[..n.min(16)]
                        .iter()
                        .map(|b| format!("{b:02X}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    results.push(HidEndpointProbe {
                        usage_page: info.usage_page(),
                        usage: info.usage(),
                        opened: true,
                        error: None,
                        bytes_read: n,
                        sample_hex: hex,
                    });
                }
                Err(e) => results.push(HidEndpointProbe {
                    usage_page: info.usage_page(),
                    usage: info.usage(),
                    opened: true,
                    error: Some(e.to_string()),
                    bytes_read: 0,
                    sample_hex: String::new(),
                }),
            },
            Err(e) => results.push(HidEndpointProbe {
                usage_page: info.usage_page(),
                usage: info.usage(),
                opened: false,
                error: Some(e.to_string()),
                bytes_read: 0,
                sample_hex: String::new(),
            }),
        }
    }

    if results.is_empty() {
        return Err(HidError::DeviceNotFound);
    }
    Ok(results)
}

fn open_vendor_endpoints(api: &HidApi) -> Result<Vec<(u16, HidDevice)>, HidError> {
    let mut devs = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != VENDOR_ID {
            continue;
        }
        let pid = info.product_id();
        if (pid != MOUSE_WIRED_PID && pid != DONGLE_WIRELESS_PID) || info.usage_page() < 0xFF00 {
            continue;
        }
        if let Ok(dev) = info.open_device(api) {
            devs.push((info.usage_page(), dev));
        }
    }
    if devs.is_empty() {
        return Err(HidError::DeviceNotFound);
    }
    // Prefer 0xFF02 command endpoint first, then 0xFF03 / 0xFF04.
    devs.sort_by_key(|(up, _)| match *up {
        0xFF02 => 0,
        0xFF03 => 1,
        0xFF04 => 2,
        other => other,
    });
    Ok(devs)
}

fn send_command_packet(dev: &HidDevice, pkt: &[u8; 17]) -> Option<[u8; 17]> {
    if dev.write(pkt).is_err() {
        return None;
    }
    let mut resp = [0u8; 64];
    match dev.read_timeout(&mut resp, 150) {
        Ok(n) if n >= 17 => {
            let mut out = [0u8; 17];
            out.copy_from_slice(&resp[..17]);
            Some(out)
        }
        _ => None,
    }
}

/// Reads live battery level, charging state, and voltage (mV) from the WG9S mouse.
pub fn read_battery() -> Result<BatteryStatus, HidError> {
    let api = HidApi::new()?;
    let endpoints = open_vendor_endpoints(&api)?;
    let pkt = build_read_battery_packet();

    for (_, dev) in endpoints {
        if let Some(resp) = send_command_packet(&dev, &pkt) {
            if let Some(status) = parse_battery_response(&resp) {
                return Ok(status);
            }
        }
    }
    Err(HidError::CommandFailed)
}

/// Applies DPI stages, active DPI, polling rate, debounce, and sensor settings to WG9S flash.
/// Returns the number of 17-byte HID packets acknowledged by the mouse.
pub fn apply_mouse_config(cfg: &MouseConfig) -> Result<usize, HidError> {
    let pkts = build_write_mouse_config_packets(cfg)?;
    let api = HidApi::new()?;
    let endpoints = open_vendor_endpoints(&api)?;

    for (_, dev) in endpoints {
        let mut acked = 0usize;
        for pkt in &pkts {
            if send_command_packet(&dev, pkt).is_some() {
                acked += 1;
            }
        }
        if acked > 0 {
            return Ok(acked);
        }
    }
    Err(HidError::CommandFailed)
}
