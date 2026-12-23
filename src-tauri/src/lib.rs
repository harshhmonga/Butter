pub mod models;
pub mod platform;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use models::{AudioState, BrightnessState, MouseState, RadioKind, RadiosState, SystemState};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Rect, WebviewWindow, WindowEvent};

struct PopupTiming {
    last_blur_hide: Option<Instant>,
}

#[derive(Clone, Default)]
struct AppRuntime {
    timing: Arc<Mutex<PopupTiming>>,
}

impl Default for PopupTiming {
    fn default() -> Self {
        Self { last_blur_hide: None }
    }
}

#[tauri::command]
async fn get_system_state() -> Result<SystemState, String> {
    let brightness = tokio::task::spawn_blocking(platform::get_brightness_state)
        .await
        .map_err(|e| format!("Brightness task error: {e}"))?;
    let audio = tokio::task::spawn_blocking(platform::get_audio_state)
        .await
        .map_err(|e| format!("Audio task error: {e}"))?;
    let radios = platform::get_radios_state().await;
    let mouse = tokio::task::spawn_blocking(platform::get_mouse_state)
        .await
        .map_err(|e| format!("Mouse task error: {e}"))?;
    let startup_enabled = platform::is_startup_enabled();

    Ok(SystemState {
        platform: std::env::consts::OS.to_string(),
        is_mock: !cfg!(target_os = "windows"),
        brightness,
        audio,
        radios,
        mouse,
        startup_enabled,
    })
}

#[tauri::command]
async fn set_brightness(level: u8, display_id: Option<String>) -> Result<BrightnessState, String> {
    tokio::task::spawn_blocking(move || platform::set_brightness(level.min(100), display_id))
        .await
        .map_err(|e| format!("Brightness task error: {e}"))?
}

#[tauri::command]
async fn set_master_volume(level: u8) -> Result<AudioState, String> {
    tokio::task::spawn_blocking(move || platform::set_master_volume(level.min(100)))
        .await
        .map_err(|e| format!("Audio task error: {e}"))?
}

#[tauri::command]
async fn set_master_mute(muted: bool) -> Result<AudioState, String> {
    tokio::task::spawn_blocking(move || platform::set_master_mute(muted))
        .await
        .map_err(|e| format!("Audio task error: {e}"))?
}

#[tauri::command]
async fn get_audio_sessions() -> Result<AudioState, String> {
    tokio::task::spawn_blocking(platform::get_audio_state)
        .await
        .map_err(|e| format!("Audio task error: {e}"))
}

#[tauri::command]
async fn set_app_volume(session_id: String, level: u8) -> Result<(), String> {
    tokio::task::spawn_blocking(move || platform::set_app_volume(&session_id, level.min(100)))
        .await
        .map_err(|e| format!("Audio task error: {e}"))?
}

#[tauri::command]
async fn set_app_mute(session_id: String, muted: bool) -> Result<(), String> {
    tokio::task::spawn_blocking(move || platform::set_app_mute(&session_id, muted))
        .await
        .map_err(|e| format!("Audio task error: {e}"))?
}

#[tauri::command]
async fn set_radio_state(kind: RadioKind, enabled: bool) -> Result<RadiosState, String> {
    platform::set_radio_state(kind, enabled).await
}

#[tauri::command]
async fn get_mouse_devices() -> Result<MouseState, String> {
    tokio::task::spawn_blocking(platform::get_mouse_state)
        .await
        .map_err(|e| format!("Mouse task error: {e}"))
}

#[tauri::command]
async fn set_mouse_dpi(device_id: String, dpi: u32) -> Result<MouseState, String> {
    tokio::task::spawn_blocking(move || platform::set_mouse_dpi(&device_id, dpi))
        .await
        .map_err(|e| format!("Mouse task error: {e}"))?
}

#[tauri::command]
fn set_popup_height(app: AppHandle, height: f64) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        let clamped_h = height.clamp(360.0, 680.0);
        let scale = window.scale_factor().unwrap_or(1.0);
        let old_size = window.outer_size().map_err(|e| e.to_string())?;
        let old_pos = window.outer_position().map_err(|e| e.to_string())?;
        let new_h_px = (clamped_h * scale).round() as u32;
        let new_w_px = old_size.width;
        let delta_h = new_h_px as i32 - old_size.height as i32;

        // Keep the bottom edge anchored near the taskbar when the App Mixer expands/collapses.
        let mut new_y = old_pos.y - delta_h;
        if let Ok(Some(monitor)) = window.current_monitor() {
            let mon_top = monitor.position().y + (12.0 * scale).round() as i32;
            if new_y < mon_top {
                new_y = mon_top;
            }
        }

        window
            .set_size(PhysicalSize::new(new_w_px, new_h_px))
            .map_err(|e| e.to_string())?;
        window
            .set_position(PhysicalPosition::new(old_pos.x, new_y))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn hide_popup(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
fn toggle_startup(enabled: bool) -> Result<bool, String> {
    platform::set_startup_enabled(enabled)?;
    Ok(platform::is_startup_enabled())
}

fn rect_to_physical(rect: &Rect, scale: f64) -> (i32, i32, i32, i32) {
    let (x, y) = match rect.position {
        tauri::Position::Physical(p) => (p.x, p.y),
        tauri::Position::Logical(p) => ((p.x * scale).round() as i32, (p.y * scale).round() as i32),
    };
    let (w, h) = match rect.size {
        tauri::Size::Physical(s) => (s.width as i32, s.height as i32),
        tauri::Size::Logical(s) => (
            (s.width * scale).round() as i32,
            (s.height * scale).round() as i32,
        ),
    };
    (x, y, w, h)
}

fn position_near_tray(window: &WebviewWindow, tray_rect: Option<&Rect>) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let win_size = window
        .outer_size()
        .unwrap_or(PhysicalSize::new((356.0 * scale) as u32, (470.0 * scale) as u32));
    let win_w = win_size.width as i32;
    let win_h = win_size.height as i32;
    let gap = (12.0 * scale).round() as i32;

    let monitor = tray_rect
        .and_then(|r| {
            let (rx, ry, rw, rh) = rect_to_physical(r, scale);
            let cx = rx + rw / 2;
            let cy = ry + rh / 2;
            window.available_monitors().ok()?.into_iter().find(|m| {
                let mp = m.position();
                let ms = m.size();
                cx >= mp.x && cx < mp.x + ms.width as i32 && cy >= mp.y && cy < mp.y + ms.height as i32
            })
        })
        .or_else(|| window.primary_monitor().ok().flatten());

    let Some(monitor) = monitor else {
        return;
    };

    let mon_pos = *monitor.position();
    let mon_size = *monitor.size();
    let mon_right = mon_pos.x + mon_size.width as i32;
    let mon_bottom = mon_pos.y + mon_size.height as i32;
    let taskbar_reserve = (48.0 * scale).round() as i32;

    let (target_x, target_y) = if let Some(rect) = tray_rect {
        let (rx, ry, rw, rh) = rect_to_physical(rect, scale);
        let center_x = rx + rw / 2;
        let center_y = ry + rh / 2;

        // Handle top vs bottom taskbar seamlessly.
        let is_top_bar = center_y < mon_pos.y + (mon_size.height as i32 / 2);
        let y = if is_top_bar {
            ry + rh + gap
        } else {
            ry - win_h - gap
        };

        let x = center_x - win_w / 2;
        (x, y)
    } else {
        (mon_right - win_w - gap, mon_bottom - win_h - taskbar_reserve - gap)
    };

    let clamped_x = target_x.clamp(mon_pos.x + gap, (mon_right - win_w - gap).max(mon_pos.x + gap));
    let clamped_y = target_y.clamp(mon_pos.y + gap, (mon_bottom - win_h - gap).max(mon_pos.y + gap));

    let _ = window.set_position(PhysicalPosition::new(clamped_x, clamped_y));
}

fn toggle_popup(app: &AppHandle, tray_rect: Option<&Rect>, force_show: bool) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    let runtime = app.state::<AppRuntime>();
    let just_blurred = runtime
        .timing
        .lock()
        .ok()
        .and_then(|t| t.last_blur_hide)
        .map(|instant| instant.elapsed() < Duration::from_millis(220))
        .unwrap_or(false);

    if just_blurred && !force_show {
        // Clicking the tray icon triggered a blur hide right before the click event; stay closed.
        return;
    }

    let is_visible = window.is_visible().unwrap_or(false);
    if is_visible && !force_show {
        let _ = window.hide();
        return;
    }

    position_near_tray(&window, tray_rect);
    let _ = window.show();
    let _ = window.set_focus();
    let _ = app.emit("butter://refresh", ());
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = env_logger::try_init();

    tauri::Builder::default()
        .manage(AppRuntime::default())
        .setup(|app| {
            // Apply subtle native translucency on Windows 11/10.
            #[cfg(target_os = "windows")]
            if let Some(window) = app.get_webview_window("main") {
                if window_vibrancy::apply_acrylic(&window, Some((18, 20, 26, 205))).is_err() {
                    let _ = window_vibrancy::apply_mica(&window, Some(true));
                }
            }

            // Build right-click system tray menu.
            let open_item = MenuItem::with_id(app, "open", "Open Butter", true, None::<&str>)?;
            let refresh_item = MenuItem::with_id(app, "refresh", "Refresh Devices", true, None::<&str>)?;
            let startup_label = if platform::is_startup_enabled() {
                "✓ Start with Windows"
            } else {
                "Start with Windows"
            };
            let startup_item = MenuItem::with_id(app, "startup", startup_label, true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Butter", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &refresh_item, &startup_item, &sep, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id("butter-tray")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip("Butter — Quick Controls");

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            let startup_item_clone = startup_item.clone();
            tray_builder
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "open" => toggle_popup(app, None, true),
                    "refresh" => {
                        let _ = app.emit("butter://refresh", ());
                    }
                    "startup" => {
                        let next = !platform::is_startup_enabled();
                        if platform::set_startup_enabled(next).is_ok() {
                            let label = if next {
                                "✓ Start with Windows"
                            } else {
                                "Start with Windows"
                            };
                            let _ = startup_item_clone.set_text(label);
                            let _ = app.emit("butter://refresh", ());
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        rect,
                        ..
                    } = event
                    {
                        toggle_popup(tray.app_handle(), Some(&rect), false);
                    }
                })
                .build(app)?;

            // Auto-hide popup whenever it loses focus (standard Windows flyout UX).
            if let Some(window) = app.get_webview_window("main") {
                let win_clone = window.clone();
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::Focused(false) = event {
                        if win_clone.is_visible().unwrap_or(false) {
                            let runtime = app_handle.state::<AppRuntime>();
                            if let Ok(mut t) = runtime.timing.lock() {
                                t.last_blur_hide = Some(Instant::now());
                            }
                            let _ = win_clone.hide();
                        }
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_system_state,
            set_brightness,
            set_master_volume,
            set_master_mute,
            get_audio_sessions,
            set_app_volume,
            set_app_mute,
            set_radio_state,
            get_mouse_devices,
            set_mouse_dpi,
            set_popup_height,
            hide_popup,
            toggle_startup,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Butter");
}
