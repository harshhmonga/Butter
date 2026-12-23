//! Display brightness control for Windows.
//! - Internal laptop panels: WMI `ROOT\WMI` (`WmiMonitorBrightness` & `WmiMonitorBrightnessMethods::WmiSetBrightness`).
//! - External desktop monitors: DXVA2 High-Level Monitor Configuration API (`GetMonitorBrightness` / `SetMonitorBrightness`).

use windows::core::{w, BSTR, PCWSTR, VARIANT};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
    RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Wmi::{
    IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE,
};

use super::ComGuard;
use crate::models::{BrightnessState, DisplayInfo};

// RPC_C_AUTHN_WINNT (10) / RPC_C_AUTHZ_NONE (0)
const RPC_C_AUTHN_WINNT: u32 = 10;
const RPC_C_AUTHZ_NONE: u32 = 0;

fn connect_wmi_root() -> Result<IWbemServices, String> {
    unsafe {
        let locator: IWbemLocator =
            CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("CoCreateInstance(WbemLocator) failed: {e}"))?;

        let namespace = BSTR::from(r"ROOT\WMI");
        let services = locator
            .ConnectServer(
                &namespace,
                &BSTR::default(),
                &BSTR::default(),
                &BSTR::default(),
                0,
                &BSTR::default(),
                None,
            )
            .map_err(|e| format!("WMI ConnectServer(ROOT\\WMI) failed: {e}"))?;

        // Ensure proper authentication blanket on the WMI proxy.
        CoSetProxyBlanket(
            &services,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
        .map_err(|e| format!("CoSetProxyBlanket failed: {e}"))?;

        Ok(services)
    }
}

fn variant_to_u32(var: &VARIANT) -> Option<u32> {
    u8::try_from(var)
        .ok()
        .map(u32::from)
        .or_else(|| u32::try_from(var).ok())
        .or_else(|| i32::try_from(var).ok().and_then(|v| u32::try_from(v).ok()))
}

fn variant_to_string(var: &VARIANT) -> Option<String> {
    BSTR::try_from(var).ok().map(|b| b.to_string())
}

fn query_wmi_displays() -> Vec<DisplayInfo> {
    let mut displays = Vec::new();
    let Ok(_com) = ComGuard::init_mta() else {
        return displays;
    };
    let Ok(services) = connect_wmi_root() else {
        return displays;
    };

    unsafe {
        let lang = BSTR::from("WQL");
        let query = BSTR::from("SELECT InstanceName, CurrentBrightness FROM WmiMonitorBrightness");
        let Ok(enumerator) = services.ExecQuery(
            &lang,
            &query,
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        ) else {
            return displays;
        };

        let mut index = 0usize;
        loop {
            let mut objs = [None; 1];
            let mut returned = 0u32;
            let res = enumerator.Next(WBEM_INFINITE, &mut objs, &mut returned);
            if res.is_err() || returned == 0 {
                break;
            }
            let Some(obj) = objs[0].as_ref() else {
                continue;
            };

            let mut cur_var = VARIANT::default();
            let brightness = if obj
                .Get(w!("CurrentBrightness"), 0, &mut cur_var, None, None)
                .is_ok()
            {
                variant_to_u32(&cur_var).unwrap_or(100).min(100) as u8
            } else {
                continue;
            };

            let mut inst_var = VARIANT::default();
            let instance_id = if obj
                .Get(w!("InstanceName"), 0, &mut inst_var, None, None)
                .is_ok()
            {
                variant_to_string(&inst_var).unwrap_or_else(|| format!("internal-{index}"))
            } else {
                format!("internal-{index}")
            };

            let label = if index == 0 {
                "Built-in Display".to_string()
            } else {
                format!("Internal Display {}", index + 1)
            };

            displays.push(DisplayInfo {
                id: format!("wmi:{instance_id}"),
                name: label,
                backend: "wmi".into(),
                brightness,
                min: 0,
                max: 100,
            });
            index += 1;
        }
    }

    displays
}

fn set_wmi_brightness(level: u8, target_instance: Option<&str>) -> Result<usize, String> {
    let _com = ComGuard::init_mta()?;
    let services = connect_wmi_root()?;
    let mut updated = 0usize;

    unsafe {
        let lang = BSTR::from("WQL");
        let query = BSTR::from("SELECT * FROM WmiMonitorBrightnessMethods");
        let enumerator = services
            .ExecQuery(
                &lang,
                &query,
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
            .map_err(|e| format!("WMI brightness query failed: {e}"))?;

        let class_name = BSTR::from("WmiMonitorBrightnessMethods");
        let method_name = BSTR::from("WmiSetBrightness");
        let mut class_obj = None;
        services
            .GetObject(&class_name, Default::default(), None, Some(&mut class_obj), None)
            .map_err(|e| format!("WMI GetObject(WmiMonitorBrightnessMethods) failed: {e}"))?;
        let class_obj = class_obj.ok_or("WmiMonitorBrightnessMethods class unavailable")?;

        let mut in_sig = None;
        class_obj
            .GetMethod(&method_name, 0, &mut in_sig, None)
            .map_err(|e| format!("WMI GetMethod(WmiSetBrightness) failed: {e}"))?;
        let in_sig = in_sig.ok_or("WmiSetBrightness signature missing")?;

        loop {
            let mut objs = [None; 1];
            let mut returned = 0u32;
            if enumerator.Next(WBEM_INFINITE, &mut objs, &mut returned).is_err() || returned == 0 {
                break;
            }
            let Some(obj) = objs[0].as_ref() else {
                continue;
            };

            if let Some(target) = target_instance {
                let mut inst_var = VARIANT::default();
                let inst_name = if obj
                    .Get(w!("InstanceName"), 0, &mut inst_var, None, None)
                    .is_ok()
                {
                    variant_to_string(&inst_var).unwrap_or_default()
                } else {
                    String::new()
                };
                if inst_name != target {
                    continue;
                }
            }

            let mut path_var = VARIANT::default();
            if obj.Get(w!("__PATH"), 0, &mut path_var, None, None).is_err() {
                continue;
            }
            let path_str = variant_to_string(&path_var).unwrap_or_default();
            if path_str.is_empty() {
                continue;
            }

            let in_params = in_sig
                .SpawnInstance(0)
                .map_err(|e| format!("SpawnInstance failed: {e}"))?;
            let timeout_var = VARIANT::from(1u32);
            let brightness_var = VARIANT::from(level.min(100));

            let _ = in_params.Put(w!("Timeout"), 0, &timeout_var, 0);
            let _ = in_params.Put(w!("Brightness"), 0, &brightness_var, 0);

            let obj_path = BSTR::from(path_str);
            if services
                .ExecMethod(&obj_path, &method_name, Default::default(), None, &in_params, None, None)
                .is_ok()
            {
                updated += 1;
            }
        }
    }

    Ok(updated)
}

unsafe extern "system" fn enum_monitor_cb(
    h_monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HMONITOR>);
    list.push(h_monitor);
    BOOL(1)
}

fn enumerate_hmonitors() -> Vec<HMONITOR> {
    let mut monitors = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor_cb),
            LPARAM(&mut monitors as *mut _ as isize),
        );
    }
    monitors
}

fn physical_monitor_name(pm: &PHYSICAL_MONITOR, fallback_idx: usize) -> String {
    let len = pm
        .szPhysicalMonitorDescription
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(pm.szPhysicalMonitorDescription.len());
    let s = String::from_utf16_lossy(&pm.szPhysicalMonitorDescription[..len])
        .trim()
        .to_string();
    if s.is_empty() || s.eq_ignore_ascii_case("Generic PnP Monitor") {
        format!("External Display {}", fallback_idx + 1)
    } else {
        s
    }
}

fn query_ddc_displays() -> Vec<DisplayInfo> {
    let mut displays = Vec::new();
    let mut idx = 0usize;

    for hmon in enumerate_hmonitors() {
        unsafe {
            let mut count = 0u32;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_err() || count == 0 {
                continue;
            }
            let mut phys = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(hmon, &mut phys).is_err() {
                continue;
            }
            for (pm_i, pm) in phys.iter().enumerate() {
                let mut min_b = 0u32;
                let mut cur_b = 0u32;
                let mut max_b = 0u32;
                if GetMonitorBrightness(pm.hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b) != 0
                    && max_b > min_b
                {
                    let pct = (((cur_b.saturating_sub(min_b)) as f32 / (max_b - min_b) as f32) * 100.0)
                        .round()
                        .clamp(0.0, 100.0) as u8;
                    displays.push(DisplayInfo {
                        id: format!("ddc:{}:{pm_i}", hmon.0 as usize),
                        name: physical_monitor_name(pm, idx),
                        backend: "ddc".into(),
                        brightness: pct,
                        min: min_b.min(100) as u8,
                        max: max_b.min(100) as u8,
                    });
                    idx += 1;
                }
            }
            let _ = DestroyPhysicalMonitors(&phys);
        }
    }

    displays
}

fn set_ddc_brightness(level_pct: u8, target_id: Option<&str>) -> usize {
    let mut updated = 0usize;
    let pct = level_pct.min(100) as f32 / 100.0;

    for hmon in enumerate_hmonitors() {
        unsafe {
            let mut count = 0u32;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_err() || count == 0 {
                continue;
            }
            let mut phys = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(hmon, &mut phys).is_err() {
                continue;
            }
            for (pm_i, pm) in phys.iter().enumerate() {
                let id = format!("ddc:{}:{pm_i}", hmon.0 as usize);
                if let Some(target) = target_id {
                    if id != target {
                        continue;
                    }
                }
                let mut min_b = 0u32;
                let mut cur_b = 0u32;
                let mut max_b = 0u32;
                if GetMonitorBrightness(pm.hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b) != 0
                    && max_b > min_b
                {
                    let target_raw = min_b + ((max_b - min_b) as f32 * pct).round() as u32;
                    if SetMonitorBrightness(pm.hPhysicalMonitor, target_raw) != 0 {
                        updated += 1;
                    }
                }
            }
            let _ = DestroyPhysicalMonitors(&phys);
        }
    }

    updated
}

pub fn get_brightness_state() -> BrightnessState {
    let mut displays = query_wmi_displays();
    let ddc = query_ddc_displays();
    displays.extend(ddc);

    if displays.is_empty() {
        BrightnessState {
            level: 0,
            supported: false,
            displays,
            message: Some("No WMI or DDC/CI brightness-capable display found".into()),
        }
    } else {
        let level = displays[0].brightness;
        BrightnessState {
            level,
            supported: true,
            displays,
            message: None,
        }
    }
}

pub fn set_brightness(level: u8, display_id: Option<String>) -> Result<BrightnessState, String> {
    let level = level.min(100);
    let mut updated = 0usize;

    match display_id.as_deref() {
        Some(id) if id.starts_with("wmi:") => {
            let inst = id.trim_start_matches("wmi:");
            updated += set_wmi_brightness(level, Some(inst)).unwrap_or(0);
        }
        Some(id) if id.starts_with("ddc:") => {
            updated += set_ddc_brightness(level, Some(id));
        }
        _ => {
            updated += set_wmi_brightness(level, None).unwrap_or(0);
            updated += set_ddc_brightness(level, None);
        }
    }

    let mut state = get_brightness_state();
    if updated == 0 && !state.supported {
        return Err("No controllable display found (enable DDC/CI on external monitors)".into());
    }
    if updated > 0 {
        state.level = level;
    }
    Ok(state)
}
