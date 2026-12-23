//! Logitech mouse DPI control via HID++ 2.0 Feature `0x2201` (`AdjustableDpi`).
//! Supports both corded mice (`device_index = 0xFF`) and Unifying/Lightspeed receivers (slots 1..=6).

use hidapi::{HidApi, HidDevice};

use crate::models::MouseDeviceInfo;

const REPORT_SHORT: u8 = 0x10;
const SHORT_LEN: usize = 7;
const LONG_LEN: usize = 20;

const ROOT_FEATURE_IDX: u8 = 0x00;
const FEATURE_ADJUSTABLE_DPI: u16 = 0x2201;
const SWID: u8 = 0x0A;

fn open_hidpp_interfaces(api: &HidApi, vid: u16, pid: u16) -> Vec<HidDevice> {
    let mut devices = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != vid || info.product_id() != pid {
            continue;
        }
        // Logitech HID++ vendor usage page is 0xFF00.
        if info.usage_page() == 0xFF00 {
            if let Ok(dev) = info.open_device(api) {
                devices.push(dev);
            }
        }
    }
    devices
}

fn hidpp_request(
    dev: &HidDevice,
    dev_index: u8,
    feature_idx: u8,
    function_id: u8,
    params: &[u8],
) -> Option<[u8; LONG_LEN]> {
    let mut req = [0u8; SHORT_LEN];
    req[0] = REPORT_SHORT;
    req[1] = dev_index;
    req[2] = feature_idx;
    req[3] = ((function_id & 0x0F) << 4) | (SWID & 0x0F);
    let n = params.len().min(3);
    req[4..4 + n].copy_from_slice(&params[..n]);

    dev.write(&req).ok()?;

    let mut resp = [0u8; LONG_LEN];
    for _ in 0..8 {
        let len = dev.read_timeout(&mut resp, 80).ok()?;
        if len >= 7
            && (resp[0] == 0x10 || resp[0] == 0x11)
            && resp[1] == dev_index
            && resp[2] == feature_idx
            && (resp[3] & 0x0F) == SWID
        {
            return Some(resp);
        }
    }
    None
}

fn resolve_adjustable_dpi_slot(dev: &HidDevice) -> Option<(u8, u8)> {
    let [hi, lo] = FEATURE_ADJUSTABLE_DPI.to_be_bytes();
    for dev_idx in [0xFFu8, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06] {
        if let Some(resp) = hidpp_request(dev, dev_idx, ROOT_FEATURE_IDX, 0x00, &[hi, lo, 0x00]) {
            let feature_idx = resp[4];
            if feature_idx != 0x00 {
                return Some((dev_idx, feature_idx));
            }
        }
    }
    None
}

fn get_sensor_dpi(dev: &HidDevice, dev_idx: u8, feat_idx: u8) -> Option<u32> {
    // Function 1 = getSensorDpi(sensorIdx = 0)
    let resp = hidpp_request(dev, dev_idx, feat_idx, 0x01, &[0x00])?;
    let dpi = u16::from_be_bytes([resp[5], resp[6]]) as u32;
    if (50..=44_000).contains(&dpi) {
        Some(dpi)
    } else {
        None
    }
}

pub fn probe_device(
    api: &HidApi,
    vid: u16,
    pid: u16,
    product_name: Option<&str>,
    driver_detected: Option<String>,
) -> Option<MouseDeviceInfo> {
    let handles = open_hidpp_interfaces(api, vid, pid);
    if handles.is_empty() {
        return None;
    }

    let mut current_dpi = None;
    let mut found_dpi_feature = false;
    for dev in &handles {
        if let Some((dev_idx, feat_idx)) = resolve_adjustable_dpi_slot(dev) {
            found_dpi_feature = true;
            current_dpi = get_sensor_dpi(dev, dev_idx, feat_idx);
            break;
        }
    }

    if !found_dpi_feature {
        return None;
    }

    let name = product_name.unwrap_or("Logitech HID++ Mouse").to_string();

    Some(MouseDeviceInfo {
        id: format!("{vid:04x}:{pid:04x}"),
        name,
        brand: "Logitech".into(),
        vendor_id: vid,
        product_id: pid,
        protocol: "HID++ 2.0 (0x2201)".into(),
        driver_detected,
        supports_hardware_dpi: true,
        dpi: current_dpi.unwrap_or(0),
        min_dpi: 100,
        max_dpi: 25_600,
        step: 50,
        presets: vec![400, 800, 1600, 3200],
        message: None,
    })
}

pub fn set_dpi(api: &HidApi, vid: u16, pid: u16, dpi: u32) -> Result<u32, String> {
    let target = (dpi.clamp(100, 25_600) / 50 * 50) as u16;
    let [hi, lo] = target.to_be_bytes();

    let handles = open_hidpp_interfaces(api, vid, pid);
    for dev in &handles {
        if let Some((dev_idx, feat_idx)) = resolve_adjustable_dpi_slot(dev) {
            // Function 2 = setSensorDpi(sensorIdx = 0, dpi_be16)
            if hidpp_request(dev, dev_idx, feat_idx, 0x02, &[0x00, hi, lo]).is_some() {
                return Ok(target as u32);
            }
        }
    }

    Err("Logitech mouse did not acknowledge HID++ 2.0 DPI update".into())
}
