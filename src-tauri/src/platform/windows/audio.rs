//! Windows Core Audio (WASAPI) backend for master volume and per-app audio mixer.

use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDevice,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ,
};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::core::GUID;

use super::ComGuard;
use crate::models::{AudioSessionInfo, AudioState};

// PKEY_Device_FriendlyName = {a45c254e-df1c-4efd-8020-67d146a850e0}, 14
const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

fn default_render_device() -> Result<IMMDevice, String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("Failed to create MMDeviceEnumerator: {e}"))?;
        enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .map_err(|e| format!("Failed to get default audio output: {e}"))
    }
}

fn friendly_device_name(device: &IMMDevice) -> String {
    unsafe {
        let Ok(store) = device.OpenPropertyStore(STGM_READ) else {
            return "Default Output".into();
        };
        let Ok(mut prop) = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME) else {
            return "Default Output".into();
        };
        let name = PropVariantToStringAlloc(&prop)
            .ok()
            .and_then(|p| {
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            })
            .unwrap_or_else(|| "Default Output".into());
        let _ = PropVariantClear(&mut prop);
        name
    }
}

fn process_name_from_pid(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size).is_ok();
        let _ = CloseHandle(handle);
        if !ok || size == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        let stem = std::path::Path::new(&path)
            .file_stem()
            .and_then(|s| s.to_str())?
            .to_string();
        Some(prettify_app_name(&stem))
    }
}

fn prettify_app_name(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    match lower.as_str() {
        "chrome" => "Chrome".into(),
        "msedge" => "Microsoft Edge".into(),
        "firefox" => "Firefox".into(),
        "spotify" => "Spotify".into(),
        "discord" => "Discord".into(),
        "vlc" => "VLC".into(),
        "obs64" | "obs32" => "OBS Studio".into(),
        "code" => "VS Code".into(),
        "steam" | "steamwebhelper" => "Steam".into(),
        "teams" | "ms-teams" => "Teams".into(),
        "zoom" => "Zoom".into(),
        "telegram" => "Telegram".into(),
        "whatsapp" => "WhatsApp".into(),
        _ => {
            let mut chars = raw.chars();
            match chars.next() {
                None => "Unknown App".into(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        }
    }
}

fn pwstr_to_string(ptr: PWSTR) -> String {
    unsafe {
        if ptr.is_null() {
            return String::new();
        }
        let s = ptr.to_string().unwrap_or_default();
        CoTaskMemFree(Some(ptr.0 as *const _));
        s
    }
}

pub fn get_audio_state() -> AudioState {
    let fallback = AudioState {
        master_volume: 0,
        master_muted: false,
        output_device: "No Output Device".into(),
        sessions: Vec::new(),
    };

    let Ok(_com) = ComGuard::init_mta() else {
        return fallback;
    };
    let Ok(device) = default_render_device() else {
        return fallback;
    };

    let output_device = friendly_device_name(&device);

    let (master_volume, master_muted) = unsafe {
        match device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
            Ok(ep) => {
                let vol = ep.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                ((vol * 100.0).round().clamp(0.0, 100.0) as u8, muted)
            }
            Err(_) => (0, false),
        }
    };

    let mut sessions = Vec::new();
    unsafe {
        if let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
            if let Ok(enumerator) = manager.GetSessionEnumerator() {
                let count = enumerator.GetCount().unwrap_or(0);
                for i in 0..count {
                    let Ok(ctrl) = enumerator.GetSession(i) else {
                        continue;
                    };
                    let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                        continue;
                    };
                    let Ok(simple) = ctrl.cast::<ISimpleAudioVolume>() else {
                        continue;
                    };

                    let is_system = ctrl2.IsSystemSoundsSession() == S_OK;
                    let pid = ctrl2.GetProcessId().unwrap_or(0);
                    let id = ctrl2
                        .GetSessionInstanceIdentifier()
                        .map(pwstr_to_string)
                        .unwrap_or_else(|_| format!("session-{pid}-{i}"));

                    let display_name = ctrl2
                        .GetDisplayName()
                        .map(pwstr_to_string)
                        .unwrap_or_default();

                    let name = if is_system {
                        "System Sounds".into()
                    } else if !display_name.is_empty() && !display_name.starts_with('@') {
                        display_name
                    } else {
                        process_name_from_pid(pid).unwrap_or_else(|| format!("App ({pid})"))
                    };

                    let volume = simple
                        .GetMasterVolume()
                        .map(|v| (v * 100.0).round().clamp(0.0, 100.0) as u8)
                        .unwrap_or(100);
                    let muted = simple.GetMute().map(|b| b.as_bool()).unwrap_or(false);

                    sessions.push(AudioSessionInfo {
                        id,
                        pid,
                        name,
                        volume,
                        muted,
                        is_system,
                    });
                }
            }
        }
    }

    // Keep user apps first (alphabetical), System Sounds at the bottom.
    sessions.sort_by(|a, b| {
        a.is_system
            .cmp(&b.is_system)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    AudioState {
        master_volume,
        master_muted,
        output_device,
        sessions,
    }
}

pub fn set_master_volume(level: u8) -> Result<AudioState, String> {
    let _com = ComGuard::init_mta()?;
    let device = default_render_device()?;
    unsafe {
        let ep: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate(IAudioEndpointVolume) failed: {e}"))?;
        let scalar = (level.min(100) as f32) / 100.0;
        ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null())
            .map_err(|e| format!("SetMasterVolumeLevelScalar failed: {e}"))?;
        if level > 0 {
            let _ = ep.SetMute(false, std::ptr::null());
        }
    }
    Ok(get_audio_state())
}

pub fn set_master_mute(muted: bool) -> Result<AudioState, String> {
    let _com = ComGuard::init_mta()?;
    let device = default_render_device()?;
    unsafe {
        let ep: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate(IAudioEndpointVolume) failed: {e}"))?;
        ep.SetMute(muted, std::ptr::null())
            .map_err(|e| format!("SetMute failed: {e}"))?;
    }
    Ok(get_audio_state())
}

fn find_session_volume(session_id: &str) -> Result<ISimpleAudioVolume, String> {
    let device = default_render_device()?;
    unsafe {
        let manager: IAudioSessionManager2 = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate(IAudioSessionManager2) failed: {e}"))?;
        let enumerator = manager
            .GetSessionEnumerator()
            .map_err(|e| format!("GetSessionEnumerator failed: {e}"))?;
        let count = enumerator.GetCount().unwrap_or(0);

        for i in 0..count {
            let Ok(ctrl) = enumerator.GetSession(i) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            let id = ctrl2
                .GetSessionInstanceIdentifier()
                .map(pwstr_to_string)
                .unwrap_or_else(|_| format!("session-{pid}-{i}"));
            if id == session_id {
                return ctrl
                    .cast::<ISimpleAudioVolume>()
                    .map_err(|e| format!("cast(ISimpleAudioVolume) failed: {e}"));
            }
        }
    }
    Err("Audio session is no longer active".into())
}

pub fn set_app_volume(session_id: &str, level: u8) -> Result<(), String> {
    let _com = ComGuard::init_mta()?;
    let simple = find_session_volume(session_id)?;
    unsafe {
        let scalar = (level.min(100) as f32) / 100.0;
        simple
            .SetMasterVolume(scalar, std::ptr::null())
            .map_err(|e| format!("ISimpleAudioVolume::SetMasterVolume failed: {e}"))?;
        if level > 0 {
            let _ = simple.SetMute(false, std::ptr::null());
        }
    }
    Ok(())
}

pub fn set_app_mute(session_id: &str, muted: bool) -> Result<(), String> {
    let _com = ComGuard::init_mta()?;
    let simple = find_session_volume(session_id)?;
    unsafe {
        simple
            .SetMute(muted, std::ptr::null())
            .map_err(|e| format!("ISimpleAudioVolume::SetMute failed: {e}"))?;
    }
    Ok(())
}
