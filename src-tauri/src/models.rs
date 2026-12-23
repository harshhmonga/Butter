use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayInfo {
    pub id: String,
    pub name: String,
    /// "wmi" (internal laptop panel) or "ddc" (external monitor via DXVA2)
    pub backend: String,
    pub brightness: u8,
    pub min: u8,
    pub max: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrightnessState {
    pub level: u8,
    pub supported: bool,
    pub displays: Vec<DisplayInfo>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioSessionInfo {
    pub id: String,
    pub pid: u32,
    pub name: String,
    /// 0..=100
    pub volume: u8,
    pub muted: bool,
    pub is_system: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioState {
    /// 0..=100
    pub master_volume: u8,
    pub master_muted: bool,
    pub output_device: String,
    pub sessions: Vec<AudioSessionInfo>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RadioKind {
    Wifi,
    Bluetooth,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadioItem {
    pub kind: RadioKind,
    pub name: String,
    pub enabled: bool,
    pub available: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadiosState {
    pub wifi: RadioItem,
    pub bluetooth: RadioItem,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseDeviceInfo {
    pub id: String,
    pub name: String,
    /// "Razer", "Corsair", "Logitech", "SteelSeries", or "Windows Pointer"
    pub brand: String,
    pub vendor_id: u16,
    pub product_id: u16,
    /// Active protocol label, e.g. "Direct HID (90-byte)", "HID++ 2.0", "Bragi HID", "Pointer Speed"
    pub protocol: String,
    /// Whether an official vendor suite was detected on the system (e.g. "Synapse", "iCUE", "G HUB")
    pub driver_detected: Option<String>,
    /// True when changing real hardware sensor DPI; false when falling back to Windows pointer speed.
    pub supports_hardware_dpi: bool,
    pub dpi: u32,
    pub min_dpi: u32,
    pub max_dpi: u32,
    pub step: u32,
    pub presets: Vec<u32>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseState {
    pub active_device_id: Option<String>,
    pub devices: Vec<MouseDeviceInfo>,
    pub installed_suites: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemState {
    pub platform: String,
    pub is_mock: bool,
    pub brightness: BrightnessState,
    pub audio: AudioState,
    pub radios: RadiosState,
    pub mouse: MouseState,
    pub startup_enabled: bool,
}
