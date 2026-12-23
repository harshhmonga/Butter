//! Razer mouse DPI control via the standard 90-byte USB HID Feature Report protocol
//! (91 bytes on Windows with leading Report ID `0x00`).
//! Compatible with modern DeathAdder, Viper, Basilisk, Naga, and Cobra mice.

use std::thread;
use std::time::Duration;

use hidapi::{HidApi, HidDevice};

use crate::models::MouseDeviceInfo;

const REPORT_PAYLOAD_LEN: usize = 90;
const WIN_FEATURE_LEN: usize = REPORT_PAYLOAD_LEN + 1;

const STATUS_REQUEST: u8 = 0x00;
const STATUS_OK: u8 = 0x02;

const TX_WIRED: u8 = 0x1F;
const TX_WIRELESS_DONGLE: u8 = 0xFF;

const CLASS_DPI: u8 = 0x04;
const CMD_SET_DPI_XY: u8 = 0x05;
const CMD_GET_DPI_XY: u8 = 0x85;
const VARSTORE: u8 = 0x01;

fn build_report(transaction_id: u8, command_class: u8, command_id: u8, args: &[u8]) -> [u8; WIN_FEATURE_LEN] {
    let mut buf = [0u8; WIN_FEATURE_LEN];
    // buf[0] = 0x00 (Windows Report ID)
    let r = &mut buf[1..];
    r[0] = STATUS_REQUEST;
    r[1] = transaction_id;
    // r[2..4] = remaining packets (0x0000)
    // r[4] = protocol type (0x00)
    r[5] = args.len() as u8;
    r[6] = command_class;
    r[7] = command_id;
    let copy_len = args.len().min(80);
    r[8..8 + copy_len].copy_from_slice(&args[..copy_len]);

    // XOR checksum across payload bytes 2..=87
    let mut crc = 0u8;
    for byte in &r[2..=87] {
        crc ^= *byte;
    }
    r[88] = crc;
    r[89] = 0x00;
    buf
}

fn send_and_receive(device: &HidDevice, packet: &[u8; WIN_FEATURE_LEN]) -> Option<[u8; WIN_FEATURE_LEN]> {
    device.send_feature_report(packet).ok()?;
    thread::sleep(Duration::from_millis(8));
    let mut resp = [0u8; WIN_FEATURE_LEN];
    device.get_feature_report(&mut resp).ok()?;
    Some(resp)
}

fn open_razer_control_handles(api: &HidApi, vid: u16, pid: u16) -> Vec<HidDevice> {
    let mut candidates = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != vid || info.product_id() != pid {
            continue;
        }
        // Interface 0 is the standard control interface on Razer mice.
        if info.interface_number() == 0 || info.usage_page() == 0x0001 {
            if let Ok(dev) = info.open_device(api) {
                candidates.push(dev);
            }
        }
    }
    candidates
}

fn read_dpi_from_device(device: &HidDevice) -> Option<u32> {
    for tx in [TX_WIRED, TX_WIRELESS_DONGLE] {
        let req = build_report(tx, CLASS_DPI, CMD_GET_DPI_XY, &[VARSTORE, 0, 0, 0, 0, 0, 0]);
        if let Some(resp) = send_and_receive(device, &req) {
            let r = &resp[1..];
            if r[0] == STATUS_OK && r[6] == CLASS_DPI && r[7] == CMD_GET_DPI_XY {
                let dpi_x = u16::from_be_bytes([r[9], r[10]]) as u32;
                if (100..=45_000).contains(&dpi_x) {
                    return Some(dpi_x);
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
    let name = product_name.unwrap_or("Razer Mouse").to_string();
    let lower = name.to_ascii_lowercase();
    // Skip obvious Razer keyboards/headsets unless DPI read succeeds.
    let looks_like_non_mouse = lower.contains("keyboard")
        || lower.contains("huntsman")
        || lower.contains("blackwidow")
        || lower.contains("ornata")
        || lower.contains("kraken")
        || lower.contains("blackshark")
        || lower.contains("seiren")
        || lower.contains("mat");

    let handles = open_razer_control_handles(api, vid, pid);
    let mut detected_dpi = None;
    for dev in &handles {
        if let Some(d) = read_dpi_from_device(dev) {
            detected_dpi = Some(d);
            break;
        }
    }

    if looks_like_non_mouse && detected_dpi.is_none() {
        return None;
    }

    let is_mouse_hint = lower.contains("mouse")
        || lower.contains("viper")
        || lower.contains("deathadder")
        || lower.contains("basilisk")
        || lower.contains("naga")
        || lower.contains("cobra")
        || lower.contains("orochi")
        || lower.contains("mamba");

    if !is_mouse_hint && detected_dpi.is_none() {
        return None;
    }

    let msg = if driver_detected.is_some() {
        Some("Direct HID (if Synapse overrides, close or switch to onboard profile)".into())
    } else {
        None
    };

    Some(MouseDeviceInfo {
        id: format!("{vid:04x}:{pid:04x}"),
        name,
        brand: "Razer".into(),
        vendor_id: vid,
        product_id: pid,
        protocol: "Direct HID (90-byte)".into(),
        driver_detected,
        supports_hardware_dpi: true,
        dpi: detected_dpi.unwrap_or(0),
        min_dpi: 100,
        max_dpi: 30_000,
        step: 50,
        presets: vec![400, 800, 1600, 3200],
        message: msg,
    })
}

pub fn set_dpi(api: &HidApi, vid: u16, pid: u16, dpi: u32) -> Result<u32, String> {
    let target = (dpi.clamp(100, 30_000) / 50 * 50) as u16;
    let [hi, lo] = target.to_be_bytes();
    let args = [VARSTORE, hi, lo, hi, lo, 0x00, 0x00];

    let handles = open_razer_control_handles(api, vid, pid);
    if handles.is_empty() {
        return Err("Unable to open Razer HID control interface".into());
    }

    for dev in &handles {
        for tx in [TX_WIRED, TX_WIRELESS_DONGLE] {
            let req = build_report(tx, CLASS_DPI, CMD_SET_DPI_XY, &args);
            if let Some(resp) = send_and_receive(dev, &req) {
                let r = &resp[1..];
                if r[0] == STATUS_OK {
                    return Ok(target as u32);
                }
            }
        }
    }

    Err("Razer device did not accept the DPI report (ensure Synapse is not locking the profile)".into())
}
