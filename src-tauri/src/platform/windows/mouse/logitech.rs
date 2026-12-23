//! Logitech mouse DPI control via HID++ 2.0 Feature `0x2201` (`AdjustableDpi`).
//! Supports both corded mice (`device_index = 0xFF`) and Unifying/Lightspeed receivers (slots 1..=6).

use hidapi::{HidApi, HidDevice};

use crate::models::MouseDeviceInfo;

const REPORT_SHORT: u8 = 0x10;
const REPORT_LONG: u8 = 0x11;
const GET_SENSOR_DPI: u8 = 2;
const SET_SENSOR_DPI: u8 = 3;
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
    report: u8,
    dev_index: u8,
    feature_idx: u8,
    function_id: u8,
    params: &[u8],
) -> Option<[u8; LONG_LEN]> {
    let mut req = [0u8; LONG_LEN];
    req[0] = report;
    req[1] = dev_index;
    req[2] = feature_idx;
    req[3] = ((function_id & 0x0F) << 4) | (SWID & 0x0F);
    let n = params.len().min(3);
    req[4..4 + n].copy_from_slice(&params[..n]);

    let size = if report == REPORT_LONG { LONG_LEN } else { SHORT_LEN };
    if dev.write(&req[..size]).ok()? < size {
        return None;
    }

    for _ in 0..8 {
        let mut resp = [0u8; LONG_LEN];
        let len = dev.read_timeout(&mut resp, 120).ok()?;
        if len == 0 {
            return None;
        }
        if len < SHORT_LEN || resp[1] != dev_index {
            continue;
        }
        if matches!(resp[2], 0x8f | 0xff) && resp[3..5] == req[2..4] {
            return None;
        }
        if matches!(resp[0], REPORT_SHORT | REPORT_LONG) && resp[2..4] == req[2..4] {
            return Some(resp);
        }
    }
    None
}

struct Sensor<'a> {
    dev: &'a HidDevice,
    report: u8,
    slot: u8,
    feature: u8,
    dpi: u32,
}

fn get_sensor_dpi(dev: &HidDevice, report: u8, slot: u8, feature: u8) -> Option<u32> {
    let resp = hidpp_request(dev, report, slot, feature, GET_SENSOR_DPI, &[0])?;
    if resp[4] != 0 {
        return None;
    }
    let current = u16::from_be_bytes([resp[5], resp[6]]);
    let dpi = if current == 0 {
        u16::from_be_bytes([resp[7], resp[8]])
    } else {
        current
    };
    (dpi >= 50).then_some(u32::from(dpi))
}

fn find_sensor(handles: &[HidDevice]) -> Option<Sensor<'_>> {
    let [hi, lo] = FEATURE_ADJUSTABLE_DPI.to_be_bytes();
    // Prefer the long collection so the same handle receives long replies.
    for report in [REPORT_LONG, REPORT_SHORT] {
        for dev in handles {
            for slot in [0xff, 1, 2, 3, 4, 5, 6] {
                let Some(reply) = hidpp_request(dev, report, slot, ROOT_FEATURE_IDX, 0, &[hi, lo, 0]) else {
                    continue;
                };
                let feature = reply[4];
                if feature != 0 {
                    if let Some(dpi) = get_sensor_dpi(dev, report, slot, feature) {
                        return Some(Sensor { dev, report, slot, feature, dpi });
                    }
                }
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
    let handles = open_hidpp_interfaces(api, vid, pid);
    let sensor = find_sensor(&handles)?;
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
        dpi: sensor.dpi,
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
    let Sensor { dev, report, slot, feature, .. } = find_sensor(&handles)
        .ok_or("Could not read Logitech mouse DPI")?;
    hidpp_request(dev, report, slot, feature, SET_SENSOR_DPI, &[0, hi, lo])
        .ok_or("Logitech mouse did not acknowledge the DPI change")?;
    let actual = get_sensor_dpi(dev, report, slot, feature)
        .ok_or("Could not verify Logitech mouse DPI")?;
    if actual != u32::from(target) {
        return Err(format!("Mouse reported {actual} DPI after requesting {target} DPI"));
    }
    Ok(actual)
}
