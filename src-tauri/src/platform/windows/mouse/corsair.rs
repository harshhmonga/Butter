//! Corsair mouse DPI provider.
//! Detects modern Bragi protocol (`UsagePage 0xFF42`) and legacy NXP HID interfaces.
//! Note: When Corsair iCUE is running in software mode it can hold exclusive control
//! over profile properties; switching the mouse to Hardware/Onboard mode lets direct
//! HID updates persist immediately.

use hidapi::{HidApi, HidDevice};

use crate::models::MouseDeviceInfo;

const BRAGI_USAGE_PAGE: u16 = 0xFF42;
const LEGACY_USAGE_PAGE: u16 = 0xFF00;
const BRAGI_MAGIC_DIRECT: u8 = 0x08;
const BRAGI_CMD_SET: u8 = 0x01;
const BRAGI_CMD_GET: u8 = 0x02;
const BRAGI_PROP_DPI_X: u8 = 0x1E;
const BRAGI_PROP_DPI_Y: u8 = 0x1F;

#[derive(Clone, Copy, PartialEq, Eq)]
enum CorsairProtocol {
    Bragi,
    LegacyNxp,
}

fn find_control_interface(api: &HidApi, vid: u16, pid: u16) -> Option<(HidDevice, CorsairProtocol)> {
    let mut legacy = None;
    for info in api.device_list() {
        if info.vendor_id() != vid || info.product_id() != pid {
            continue;
        }
        if info.usage_page() == BRAGI_USAGE_PAGE {
            if let Ok(dev) = info.open_device(api) {
                return Some((dev, CorsairProtocol::Bragi));
            }
        } else if info.usage_page() == LEGACY_USAGE_PAGE && legacy.is_none() {
            legacy = info.open_device(api).ok();
        }
    }
    legacy.map(|d| (d, CorsairProtocol::LegacyNxp))
}

fn bragi_set_property(dev: &HidDevice, prop_id: u8, value_le: u16) -> bool {
    let [lo, hi] = value_le.to_le_bytes();
    let mut pkt = [0u8; 65];
    pkt[0] = 0x00; // Windows Report ID
    pkt[1] = BRAGI_MAGIC_DIRECT;
    pkt[2] = BRAGI_CMD_SET;
    pkt[3] = prop_id;
    pkt[4] = 0x00;
    pkt[5] = lo;
    pkt[6] = hi;

    if dev.write(&pkt).is_err() {
        return false;
    }
    let mut resp = [0u8; 65];
    if let Ok(len) = dev.read_timeout(&mut resp, 80) {
        return len >= 3 && resp[2] == 0x00;
    }
    false
}

fn bragi_get_property(dev: &HidDevice, prop_id: u8) -> Option<u16> {
    let mut pkt = [0u8; 65];
    pkt[0] = 0x00;
    pkt[1] = BRAGI_MAGIC_DIRECT;
    pkt[2] = BRAGI_CMD_GET;
    pkt[3] = prop_id;
    dev.write(&pkt).ok()?;

    let mut resp = [0u8; 65];
    let len = dev.read_timeout(&mut resp, 80).ok()?;
    if len >= 6 && resp[2] == 0x00 {
        return Some(u16::from_le_bytes([resp[4], resp[5]]));
    }
    None
}

fn nxp_set_dpi(dev: &HidDevice, dpi: u16) -> bool {
    let [lo, hi] = dpi.to_le_bytes();
    let mut pkt = [0u8; 65];
    pkt[0] = 0x00; // Report ID
    pkt[1] = 0x07; // Command: Write
    pkt[2] = 0x13; // DPI stage command
    pkt[3] = 0x01; // Active stage
    pkt[4] = lo;
    pkt[5] = hi;
    pkt[6] = lo;
    pkt[7] = hi;
    dev.write(&pkt).is_ok()
}

pub fn probe_device(
    api: &HidApi,
    vid: u16,
    pid: u16,
    product_name: Option<&str>,
    driver_detected: Option<String>,
) -> Option<MouseDeviceInfo> {
    let name = product_name.unwrap_or("Corsair Mouse").to_string();
    let lower = name.to_ascii_lowercase();
    let is_mouse = lower.contains("mouse")
        || lower.contains("scimitar")
        || lower.contains("m65")
        || lower.contains("m55")
        || lower.contains("m75")
        || lower.contains("dark core")
        || lower.contains("darkstar")
        || lower.contains("harpoon")
        || lower.contains("katar")
        || lower.contains("ironclaw")
        || lower.contains("sabre")
        || lower.contains("nightsword")
        || lower.contains("glaive");

    if !is_mouse {
        return None;
    }

    let (dev, proto) = find_control_interface(api, vid, pid)?;
    let (protocol_label, current_dpi) = match proto {
        CorsairProtocol::Bragi => {
            let dpi = bragi_get_property(&dev, BRAGI_PROP_DPI_X)
                .filter(|&v| (100..=26_000).contains(&v))
                .unwrap_or(0) as u32;
            ("Bragi HID (0xFF42)", dpi)
        }
        CorsairProtocol::LegacyNxp => ("NXP HID (0xFF00)", 0),
    };

    let msg = if driver_detected.is_some() {
        Some("iCUE detected — if DPI stays locked, switch mouse to Hardware mode".into())
    } else {
        Some("Direct Corsair HID control".into())
    };

    Some(MouseDeviceInfo {
        id: format!("{vid:04x}:{pid:04x}"),
        name,
        brand: "Corsair".into(),
        vendor_id: vid,
        product_id: pid,
        protocol: protocol_label.into(),
        driver_detected,
        supports_hardware_dpi: true,
        dpi: current_dpi,
        min_dpi: 100,
        max_dpi: 26_000,
        step: 50,
        presets: vec![400, 800, 1600, 3200],
        message: msg,
    })
}

pub fn set_dpi(api: &HidApi, vid: u16, pid: u16, dpi: u32) -> Result<u32, String> {
    let target = (dpi.clamp(100, 26_000) / 50 * 50) as u16;
    let Some((dev, proto)) = find_control_interface(api, vid, pid) else {
        return Err("Unable to open Corsair HID control interface".into());
    };

    match proto {
        CorsairProtocol::Bragi => {
            let ok_x = bragi_set_property(&dev, BRAGI_PROP_DPI_X, target);
            let ok_y = bragi_set_property(&dev, BRAGI_PROP_DPI_Y, target);
            if ok_x || ok_y {
                Ok(target as u32)
            } else {
                Err("Corsair Bragi firmware rejected direct DPI write (close iCUE or enable Device Memory Mode)".into())
            }
        }
        CorsairProtocol::LegacyNxp => {
            if nxp_set_dpi(&dev, target) {
                Ok(target as u32)
            } else {
                Err("Corsair legacy HID DPI write failed".into())
            }
        }
    }
}
