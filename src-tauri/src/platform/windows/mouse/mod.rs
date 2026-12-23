//! Unified Mouse DPI manager for Windows.
//! Detects installed vendor driver suites (Synapse, iCUE, G HUB, SteelSeries GG)
//! and enumerates connected HID gaming mice for direct vendor protocol DPI control.

mod corsair;
mod generic;
mod logitech;
mod razer;
mod steelseries;

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use hidapi::HidApi;
use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

use crate::models::{MouseDeviceInfo, MouseState};

pub const VID_RAZER: u16 = 0x1532;
pub const VID_LOGITECH: u16 = 0x046D;
pub const VID_CORSAIR: u16 = 0x1B1C;
pub const VID_STEELSERIES: u16 = 0x1038;

fn dpi_cache() -> &'static Mutex<HashMap<String, u32>> {
    static CACHE: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn active_selection() -> &'static Mutex<Option<String>> {
    static SEL: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    SEL.get_or_init(|| Mutex::new(None))
}

fn running_process_names() -> HashSet<String> {
    let mut names = HashSet::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return names;
        };
        if snapshot == INVALID_HANDLE_VALUE {
            return names;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                names.insert(exe);
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }
    names
}

pub fn detect_installed_suites() -> Vec<String> {
    let procs = running_process_names();
    let mut suites = Vec::new();

    let has_razer = procs.iter().any(|p| p.contains("razersynapse") || p.contains("razerapp"))
        || std::path::Path::new(r"C:\Program Files\Razer\RazerAppEngine").exists()
        || std::path::Path::new(r"C:\Program Files (x86)\Razer\Synapse3").exists();
    if has_razer {
        suites.push("Razer Synapse".into());
    }

    let has_corsair = procs.iter().any(|p| p.contains("icue"))
        || std::path::Path::new(r"C:\Program Files\Corsair\Corsair iCUE5 Software").exists()
        || std::path::Path::new(r"C:\Program Files\Corsair\CORSAIR iCUE 4 Software").exists();
    if has_corsair {
        suites.push("Corsair iCUE".into());
    }

    let has_logi = procs.iter().any(|p| p.contains("lghub"))
        || std::path::Path::new(r"C:\Program Files\LGHUB").exists();
    if has_logi {
        suites.push("Logitech G HUB".into());
    }

    let has_ss = procs.iter().any(|p| p.contains("steelseriesgg") || p.contains("steelseriesengine"))
        || std::path::Path::new(r"C:\Program Files\SteelSeries\GG").exists();
    if has_ss {
        suites.push("SteelSeries GG".into());
    }

    suites
}

fn suite_for_vendor(vendor_id: u16, suites: &[String]) -> Option<String> {
    let keyword = match vendor_id {
        VID_RAZER => "Razer",
        VID_CORSAIR => "Corsair",
        VID_LOGITECH => "Logitech",
        VID_STEELSERIES => "SteelSeries",
        _ => return None,
    };
    suites.iter().find(|s| s.contains(keyword)).cloned()
}

pub fn get_mouse_state() -> MouseState {
    let suites = detect_installed_suites();
    let mut devices: Vec<MouseDeviceInfo> = Vec::new();
    let mut checked_ids = HashSet::new();

    if let Ok(api) = HidApi::new() {
        for dev in api.device_list() {
            let vid = dev.vendor_id();
            let pid = dev.product_id();
            let id = format!("{vid:04x}:{pid:04x}");
            if !checked_ids.insert(id.clone()) {
                continue;
            }

            let product = dev
                .product_string()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            let maybe_info = match vid {
                VID_RAZER => {
                    razer::probe_device(&api, vid, pid, product.as_deref(), suite_for_vendor(vid, &suites))
                }
                VID_LOGITECH => {
                    logitech::probe_device(&api, vid, pid, product.as_deref(), suite_for_vendor(vid, &suites))
                }
                VID_CORSAIR => {
                    corsair::probe_device(&api, vid, pid, product.as_deref(), suite_for_vendor(vid, &suites))
                }
                VID_STEELSERIES => {
                    steelseries::probe_device(&api, vid, pid, product.as_deref(), suite_for_vendor(vid, &suites))
                }
                _ => None,
            };

            if let Some(mut info) = maybe_info {
                if let Ok(cache) = dpi_cache().lock() {
                    if let Some(&cached_dpi) = cache.get(&info.id) {
                        if info.dpi == 0 {
                            info.dpi = cached_dpi;
                        }
                    }
                }
                if info.dpi == 0 {
                    info.dpi = 800;
                }
                devices.push(info);
            }
        }
    }

    // Always include the universal Windows Pointer Speed fallback so the slider is useful on any PC.
    devices.push(generic::pointer_speed_device());

    let active_device_id = {
        let sel = active_selection().lock().ok().and_then(|s| s.clone());
        match sel {
            Some(id) if devices.iter().any(|d| d.id == id) => Some(id),
            _ => devices.first().map(|d| d.id.clone()),
        }
    };

    MouseState {
        active_device_id,
        devices,
        installed_suites: suites,
    }
}

pub fn set_mouse_dpi(device_id: &str, dpi: u32) -> Result<MouseState, String> {
    if device_id == generic::DEVICE_ID {
        generic::set_pointer_speed(dpi)?;
        if let Ok(mut sel) = active_selection().lock() {
            *sel = Some(device_id.to_string());
        }
        return Ok(get_mouse_state());
    }

    let parts: Vec<&str> = device_id.split(':').collect();
    if parts.len() != 2 {
        return Err(format!("Invalid mouse device ID: {device_id}"));
    }
    let vid = u16::from_str_radix(parts[0], 16).map_err(|_| "Invalid vendor ID")?;
    let pid = u16::from_str_radix(parts[1], 16).map_err(|_| "Invalid product ID")?;

    let api = HidApi::new().map_err(|e| format!("HID subsystem unavailable: {e}"))?;

    let applied_dpi = match vid {
        VID_RAZER => razer::set_dpi(&api, vid, pid, dpi)?,
        VID_LOGITECH => logitech::set_dpi(&api, vid, pid, dpi)?,
        VID_CORSAIR => corsair::set_dpi(&api, vid, pid, dpi)?,
        VID_STEELSERIES => steelseries::set_dpi(&api, vid, pid, dpi)?,
        _ => return Err("Unsupported mouse vendor for direct DPI writes".into()),
    };

    if let Ok(mut cache) = dpi_cache().lock() {
        cache.insert(device_id.to_string(), applied_dpi);
    }
    if let Ok(mut sel) = active_selection().lock() {
        *sel = Some(device_id.to_string());
    }

    Ok(get_mouse_state())
}
