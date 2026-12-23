//! Fallback Windows pointer sensitivity control (`SystemParametersInfoW`)
//! used when no supported Razer / Logitech / Corsair / SteelSeries DPI mouse is connected.

use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETMOUSESPEED,
    SPI_SETMOUSESPEED,
};

use crate::models::MouseDeviceInfo;

pub const DEVICE_ID: &str = "windows:pointer-speed";

pub fn get_pointer_speed() -> u32 {
    let mut speed: u32 = 10;
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETMOUSESPEED,
            0,
            Some(&mut speed as *mut u32 as *mut _),
            Default::default(),
        );
    }
    speed.clamp(1, 20)
}

pub fn set_pointer_speed(speed: u32) -> Result<(), String> {
    let clamped = speed.clamp(1, 20) as usize;
    unsafe {
        SystemParametersInfoW(
            SPI_SETMOUSESPEED,
            0,
            Some(clamped as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| format!("SystemParametersInfoW(SPI_SETMOUSESPEED) failed: {e}"))?;
    }
    Ok(())
}

pub fn pointer_speed_device() -> MouseDeviceInfo {
    MouseDeviceInfo {
        id: DEVICE_ID.into(),
        name: "Windows Pointer Speed".into(),
        brand: "System".into(),
        vendor_id: 0,
        product_id: 0,
        protocol: "SystemParametersInfo".into(),
        driver_detected: None,
        supports_hardware_dpi: false,
        dpi: get_pointer_speed(),
        min_dpi: 1,
        max_dpi: 20,
        step: 1,
        presets: vec![6, 10, 14, 18],
        message: Some("Fallback OS sensitivity (1–20) for any mouse".into()),
    }
}
