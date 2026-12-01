use wg9s_hid::scan_wg9s_interfaces;

fn main() {
    println!("Scanning for Fantech Kanata S Wireless (WG9S) HID interfaces...");
    match scan_wg9s_interfaces() {
        Ok(list) if list.is_empty() => {
            println!("No WG9S device found (expected VID 0x3554, PID 0xF500 or 0xF501).");
        }
        Ok(list) => {
            println!("Found {} interface(s):", list.len());
            for dev in list {
                println!(
                    "  - Mode: {:?} | PID: 0x{:04X} | Interface: {} | UsagePage: 0x{:04X} | Usage: 0x{:04X}",
                    dev.mode, dev.product_id, dev.interface_number, dev.usage_page, dev.usage
                );
            }
        }
        Err(err) => {
            eprintln!("HID scan error: {err}");
        }
    }
}
