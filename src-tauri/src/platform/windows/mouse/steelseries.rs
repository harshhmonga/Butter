//! SteelSeries Rival / Aerox direct HID DPI provider (`VID 0x1038`).

use hidapi::{HidApi, HidDevice};

use crate::models::MouseDeviceInfo;

fn open_steelseries_interface(api: &HidApi, vid: u16, pid: u16) -> Option<HidDevice> {
    for info in api.device_list() {
        if info.vendor_id() != vid || info.product_id() != pid {
            continue;
        }
        if info.usage_page() == 0xFFC0 || info.usage_page() == 0xFF00 || info.interface_number() == 0 {
            if let Ok(dev) = info.open_device(api) {
                return Some(dev);
            }
        }
    }
    None
}

pub fn probe_device(
    api: &HidApi,
    vid: u16,
    pid: u16,
    product_name: Option<&str>,
    driver_detected: Option<String>,
) -> Option<MouseDeviceInfo> {
    let name = product_name.unwrap_or("SteelSeries Mouse").to_string();
    let lower = name.to_ascii_lowercase();
    let is_mouse = lower.contains("mouse")
        || lower.contains("rival")
        || lower.contains("aerox")
        || lower.contains("sensei")
        || lower.contains("prime");

    if !is_mouse {
        return None;
    }

    let _dev = open_steelseries_interface(api, vid, pid)?;

    Some(MouseDeviceInfo {
        id: format!("{vid:04x}:{pid:04x}"),
        name,
        brand: "SteelSeries".into(),
        vendor_id: vid,
        product_id: pid,
        protocol: "Direct HID".into(),
        driver_detected,
        supports_hardware_dpi: true,
        dpi: 0,
        min_dpi: 100,
        max_dpi: 18_000,
        step: 100,
        presets: vec![400, 800, 1600, 3200],
        message: Some("SteelSeries direct sensitivity report".into()),
    })
}

pub fn set_dpi(api: &HidApi, vid: u16, pid: u16, dpi: u32) -> Result<u32, String> {
    let target = (dpi.clamp(100, 18_000) / 100 * 100) as u16;
    let Some(dev) = open_steelseries_interface(api, vid, pid) else {
        return Err("Unable to open SteelSeries HID interface".into());
    };

    // Standard Rival/Aerox CPI command (0x2D, profile 0x01, value encoded in 100-CPI steps).
    let encoded = ((target / 100).saturating_sub(1)).min(0xFF) as u8;
    let mut pkt = [0u8; 65];
    pkt[0] = 0x00; // Report ID
    pkt[1] = 0x2D;
    pkt[2] = 0x01;
    pkt[3] = encoded;

    dev.write(&pkt)
        .map_err(|e| format!("SteelSeries HID write failed: {e}"))?;

    Ok(target as u32)
}
