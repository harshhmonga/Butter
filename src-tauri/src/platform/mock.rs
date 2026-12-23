//! Realistic stateful fallback used on non-Windows hosts (macOS/Linux) so the
//! popup UI and IPC layer can be previewed and tested outside Windows.

use std::sync::{Mutex, OnceLock};

use crate::models::{
    AudioSessionInfo, AudioState, BrightnessState, DisplayInfo, MouseDeviceInfo, MouseState,
    RadioItem, RadioKind, RadiosState,
};

struct MockStore {
    brightness: BrightnessState,
    audio: AudioState,
    radios: RadiosState,
    mouse: MouseState,
    startup: bool,
}

fn store() -> &'static Mutex<MockStore> {
    static STORE: OnceLock<Mutex<MockStore>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(MockStore {
            brightness: BrightnessState {
                level: 72,
                supported: true,
                displays: vec![
                    DisplayInfo {
                        id: "mock-internal".into(),
                        name: "Built-in Display".into(),
                        backend: "wmi".into(),
                        brightness: 72,
                        min: 0,
                        max: 100,
                    },
                    DisplayInfo {
                        id: "mock-external".into(),
                        name: "Studio Monitor (DDC/CI)".into(),
                        backend: "ddc".into(),
                        brightness: 72,
                        min: 0,
                        max: 100,
                    },
                ],
                message: Some("Preview mode — native WMI/DDC runs on Windows".into()),
            },
            audio: AudioState {
                master_volume: 64,
                master_muted: false,
                output_device: "Speakers (Realtek Audio)".into(),
                sessions: vec![
                    AudioSessionInfo {
                        id: "chrome".into(),
                        pid: 4120,
                        name: "Chrome".into(),
                        volume: 80,
                        muted: false,
                        is_system: false,
                    },
                    AudioSessionInfo {
                        id: "spotify".into(),
                        pid: 8832,
                        name: "Spotify".into(),
                        volume: 55,
                        muted: false,
                        is_system: false,
                    },
                    AudioSessionInfo {
                        id: "discord".into(),
                        pid: 9416,
                        name: "Discord".into(),
                        volume: 92,
                        muted: false,
                        is_system: false,
                    },
                    AudioSessionInfo {
                        id: "system".into(),
                        pid: 0,
                        name: "System Sounds".into(),
                        volume: 30,
                        muted: false,
                        is_system: true,
                    },
                ],
            },
            radios: RadiosState {
                wifi: RadioItem {
                    kind: RadioKind::Wifi,
                    name: "Wi-Fi".into(),
                    enabled: true,
                    available: true,
                    message: None,
                },
                bluetooth: RadioItem {
                    kind: RadioKind::Bluetooth,
                    name: "Bluetooth".into(),
                    enabled: true,
                    available: true,
                    message: None,
                },
            },
            mouse: MouseState {
                active_device_id: Some("mock-razer".into()),
                installed_suites: vec!["Synapse (Preview)".into()],
                devices: vec![
                    MouseDeviceInfo {
                        id: "mock-razer".into(),
                        name: "Razer Viper V3 Pro".into(),
                        brand: "Razer".into(),
                        vendor_id: 0x1532,
                        product_id: 0x00C0,
                        protocol: "Direct HID (90-byte)".into(),
                        driver_detected: Some("Synapse".into()),
                        supports_hardware_dpi: true,
                        dpi: 1600,
                        min_dpi: 100,
                        max_dpi: 26000,
                        step: 100,
                        presets: vec![400, 800, 1600, 3200],
                        message: Some("Preview mode — live HID runs on Windows".into()),
                    },
                    MouseDeviceInfo {
                        id: "mock-logi".into(),
                        name: "Logitech G Pro X Superlight".into(),
                        brand: "Logitech".into(),
                        vendor_id: 0x046D,
                        product_id: 0xC547,
                        protocol: "HID++ 2.0 (0x2201)".into(),
                        driver_detected: None,
                        supports_hardware_dpi: true,
                        dpi: 800,
                        min_dpi: 100,
                        max_dpi: 25600,
                        step: 50,
                        presets: vec![400, 800, 1600, 3200],
                        message: Some("Preview mode — live HID++ runs on Windows".into()),
                    },
                ],
            },
            startup: false,
        })
    })
}

pub fn get_brightness_state() -> BrightnessState {
    store().lock().unwrap().brightness.clone()
}

pub fn set_brightness(level: u8, display_id: Option<String>) -> Result<BrightnessState, String> {
    let mut s = store().lock().unwrap();
    if let Some(id) = display_id {
        if let Some(d) = s.brightness.displays.iter_mut().find(|d| d.id == id) {
            d.brightness = level;
        }
    } else {
        for d in &mut s.brightness.displays {
            d.brightness = level;
        }
    }
    s.brightness.level = level;
    Ok(s.brightness.clone())
}

pub fn get_audio_state() -> AudioState {
    store().lock().unwrap().audio.clone()
}

pub fn set_master_volume(level: u8) -> Result<AudioState, String> {
    let mut s = store().lock().unwrap();
    s.audio.master_volume = level;
    if level > 0 {
        s.audio.master_muted = false;
    }
    Ok(s.audio.clone())
}

pub fn set_master_mute(muted: bool) -> Result<AudioState, String> {
    let mut s = store().lock().unwrap();
    s.audio.master_muted = muted;
    Ok(s.audio.clone())
}

pub fn set_app_volume(session_id: &str, level: u8) -> Result<(), String> {
    let mut s = store().lock().unwrap();
    if let Some(sess) = s.audio.sessions.iter_mut().find(|a| a.id == session_id) {
        sess.volume = level;
        if level > 0 {
            sess.muted = false;
        }
    }
    Ok(())
}

pub fn set_app_mute(session_id: &str, muted: bool) -> Result<(), String> {
    let mut s = store().lock().unwrap();
    if let Some(sess) = s.audio.sessions.iter_mut().find(|a| a.id == session_id) {
        sess.muted = muted;
    }
    Ok(())
}

pub async fn get_radios_state() -> RadiosState {
    store().lock().unwrap().radios.clone()
}

pub async fn set_radio_state(kind: RadioKind, enabled: bool) -> Result<RadiosState, String> {
    let mut s = store().lock().unwrap();
    match kind {
        RadioKind::Wifi => s.radios.wifi.enabled = enabled,
        RadioKind::Bluetooth => s.radios.bluetooth.enabled = enabled,
    }
    Ok(s.radios.clone())
}

pub fn get_mouse_state() -> MouseState {
    store().lock().unwrap().mouse.clone()
}

pub fn set_mouse_dpi(device_id: &str, dpi: u32) -> Result<MouseState, String> {
    let mut s = store().lock().unwrap();
    if let Some(dev) = s.mouse.devices.iter_mut().find(|d| d.id == device_id) {
        dev.dpi = dpi.clamp(dev.min_dpi, dev.max_dpi);
        s.mouse.active_device_id = Some(dev.id.clone());
    }
    Ok(s.mouse.clone())
}

pub fn is_startup_enabled() -> bool {
    store().lock().unwrap().startup
}

pub fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    store().lock().unwrap().startup = enabled;
    Ok(())
}
