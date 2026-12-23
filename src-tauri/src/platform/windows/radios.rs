//! Wi-Fi and Bluetooth radio toggling using WinRT `Windows.Devices.Radios`.

use windows::Devices::Radios::{
    Radio, RadioAccessStatus, RadioKind as WinRadioKind, RadioState,
};

use crate::models::{RadioItem, RadioKind, RadiosState};

fn unavailable_item(kind: RadioKind, name: &str, msg: &str) -> RadioItem {
    RadioItem {
        kind,
        name: name.into(),
        enabled: false,
        available: false,
        message: Some(msg.into()),
    }
}

pub async fn get_radios_state() -> RadiosState {
    tokio::task::spawn_blocking(read_radios).await.unwrap_or_else(|err| {
        let message = err.to_string();
        RadiosState {
            wifi: unavailable_item(RadioKind::Wifi, "Wi-Fi", &message),
            bluetooth: unavailable_item(RadioKind::Bluetooth, "Bluetooth", &message),
        }
    })
}

fn read_radios() -> RadiosState {
    let mut wifi = unavailable_item(RadioKind::Wifi, "Wi-Fi", "No Wi-Fi adapter found");
    let mut bluetooth = unavailable_item(RadioKind::Bluetooth, "Bluetooth", "No Bluetooth adapter found");

    let radios = match Radio::GetRadiosAsync() {
        Ok(op) => match op.get() {
            Ok(list) => list,
            Err(e) => {
                let msg = format!("Radio query failed: {e}");
                wifi.message = Some(msg.clone());
                bluetooth.message = Some(msg);
                return RadiosState { wifi, bluetooth };
            }
        },
        Err(e) => {
            let msg = format!("Radio API unavailable: {e}");
            wifi.message = Some(msg.clone());
            bluetooth.message = Some(msg);
            return RadiosState { wifi, bluetooth };
        }
    };

    for radio in &radios {
        let Ok(kind) = radio.Kind() else {
            continue;
        };
        let enabled = radio
            .State()
            .map(|s| s == RadioState::On)
            .unwrap_or(false);
        let name = radio
            .Name()
            .map(|h| h.to_string())
            .unwrap_or_default();

        match kind {
            WinRadioKind::WiFi => {
                wifi = RadioItem {
                    kind: RadioKind::Wifi,
                    name: if name.is_empty() { "Wi-Fi".into() } else { name },
                    enabled,
                    available: true,
                    message: None,
                };
            }
            WinRadioKind::Bluetooth => {
                bluetooth = RadioItem {
                    kind: RadioKind::Bluetooth,
                    name: if name.is_empty() { "Bluetooth".into() } else { name },
                    enabled,
                    available: true,
                    message: None,
                };
            }
            _ => {}
        }
    }

    RadiosState { wifi, bluetooth }
}

pub async fn set_radio_state(kind: RadioKind, enabled: bool) -> Result<RadiosState, String> {
    tokio::task::spawn_blocking(move || switch_radio(kind, enabled))
        .await
        .map_err(|err| err.to_string())?
}

fn switch_radio(kind: RadioKind, enabled: bool) -> Result<RadiosState, String> {
    let access = Radio::RequestAccessAsync()
        .map_err(|e| format!("Radio::RequestAccessAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("Radio access request error: {e}"))?;

    if access != RadioAccessStatus::Allowed {
        return Err(format!("Windows denied radio control access ({access:?})"));
    }

    let radios = Radio::GetRadiosAsync()
        .map_err(|e| format!("Radio::GetRadiosAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("Failed to enumerate radios: {e}"))?;

    let target_kind = match kind {
        RadioKind::Wifi => WinRadioKind::WiFi,
        RadioKind::Bluetooth => WinRadioKind::Bluetooth,
    };
    let target_state = if enabled {
        RadioState::On
    } else {
        RadioState::Off
    };

    let mut found = false;
    for radio in &radios {
        if let Ok(rkind) = radio.Kind() {
            if rkind == target_kind {
                found = true;
                radio
                    .SetStateAsync(target_state)
                    .map_err(|e| format!("SetStateAsync failed: {e}"))?
                    .get()
                    .map_err(|e| format!("Failed to switch radio state: {e}"))?;
            }
        }
    }

    if !found {
        return Err(match kind {
            RadioKind::Wifi => "No Wi-Fi adapter found".into(),
            RadioKind::Bluetooth => "No Bluetooth adapter found".into(),
        });
    }

    Ok(read_radios())
}
