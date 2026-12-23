use crate::models::{AudioState, BrightnessState, MouseState, RadioKind, RadiosState};

#[cfg(target_os = "windows")]
mod windows;

#[cfg(not(target_os = "windows"))]
mod mock;

#[cfg(target_os = "windows")]
use self::windows as backend;

#[cfg(not(target_os = "windows"))]
use self::mock as backend;

pub fn get_brightness_state() -> BrightnessState {
    backend::get_brightness_state()
}

pub fn set_brightness(level: u8, display_id: Option<String>) -> Result<BrightnessState, String> {
    backend::set_brightness(level, display_id)
}

pub fn get_audio_state() -> AudioState {
    backend::get_audio_state()
}

pub fn set_master_volume(level: u8) -> Result<AudioState, String> {
    backend::set_master_volume(level)
}

pub fn set_master_mute(muted: bool) -> Result<AudioState, String> {
    backend::set_master_mute(muted)
}

pub fn set_app_volume(session_id: &str, level: u8) -> Result<(), String> {
    backend::set_app_volume(session_id, level)
}

pub fn set_app_mute(session_id: &str, muted: bool) -> Result<(), String> {
    backend::set_app_mute(session_id, muted)
}

pub async fn get_radios_state() -> RadiosState {
    backend::get_radios_state().await
}

pub async fn set_radio_state(kind: RadioKind, enabled: bool) -> Result<RadiosState, String> {
    backend::set_radio_state(kind, enabled).await
}

pub fn get_mouse_state() -> MouseState {
    backend::get_mouse_state()
}

pub fn set_mouse_dpi(device_id: &str, dpi: u32) -> Result<MouseState, String> {
    backend::set_mouse_dpi(device_id, dpi)
}

pub fn is_startup_enabled() -> bool {
    backend::is_startup_enabled()
}

pub fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    backend::set_startup_enabled(enabled)
}
