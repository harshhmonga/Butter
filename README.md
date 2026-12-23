# Butter

A minimal, modern **Rust** system-tray popup for **Windows** that puts your essential hardware controls one click away from the taskbar.

## Using Butter on Windows 10 or 11 (Intel or AMD 64-bit)

[Download Butter-Setup.exe](https://github.com/harshhmonga/Butter/raw/refs/heads/main/dist/Butter-Setup.exe)

Double-click **Butter-Setup.exe**. It installs Butter for your account, creates Desktop and Start menu shortcuts, and opens the controls. If Microsoft Edge WebView2 is missing, setup needs an internet connection to install it.

Click outside the panel to hide it. Click Butter by the clock to reopen it, or double-click the desktop shortcut. Check the **^** button if the icon is hidden. Right-click the icon for **Start with Windows** or **Quit Butter**.

For the portable version, extract **Butter-Portable.zip** first. Keep both files together and double-click **Butter.exe**. This version needs WebView2 already installed.

## Features

1. **Display Brightness**
   - Internal laptop panels via **WMI** (`WmiMonitorBrightness` / `WmiMonitorBrightnessMethods::WmiSetBrightness`)
   - External desktop monitors via **DXVA2 / DDC/CI** (`GetMonitorBrightness` / `SetMonitorBrightness`)
   - Multi-monitor selector appears automatically when more than one controllable display is detected
2. **System Volume & Per-App Mixer**
   - Master volume slider and one-tap mute via **WASAPI** (`IAudioEndpointVolume`)
   - Expandable **App volumes** dropdown listing active audio sessions (`IAudioSessionManager2` / `ISimpleAudioVolume`) with per-app volume sliders and mute buttons
3. **Wi-Fi & Bluetooth Toggles**
   - Direct radio switching via **WinRT** (`Windows.Devices.Radios.Radio`)
   - Clear active, off, and unavailable states
4. **Mouse DPI Control**
   - Automatically scans connected USB HID mice and detects installed vendor software (Razer Synapse, Corsair iCUE, Logitech G HUB, SteelSeries GG)
   - Direct hardware protocol support:
     - **Razer** (`0x1532`): 90-byte USB HID Feature Report protocol (`class 0x04`, `cmd 0x05` / `0x85`, wired & wireless dongle transaction IDs, XOR CRC checksum)
     - **Logitech** (`0x046D`): HID++ 2.0 Feature `0x2201` (`AdjustableDpi`) over corded & receiver slots (`0xFF`, `0x01..=0x06`)
     - **Corsair** (`0x1B1C`): Bragi (`0xFF42`) & legacy NXP (`0xFF00`) HID interfaces
     - **SteelSeries** (`0x1038`): Direct Rival/Aerox CPI HID report
     - **Fallback (any mouse)**: Windows Pointer Speed (`1–20`) via `SystemParametersInfoW` when no supported gaming mouse is connected
   - Quick preset chips (`400`, `800`, `1600`, `3200`) + fine DPI slider
5. **Taskbar-First Minimal UI**
   - Zero-build frontend (vanilla HTML/CSS/JS — **no Node.js or npm required**)
   - Click the tray icon to open a frosted-glass popup anchored above the taskbar
   - Auto-hides on focus loss or `Esc`
   - Right-click tray menu includes **Open Butter**, **Refresh Devices**, **Start with Windows** (registry toggle), and **Quit Butter**

## Project Structure

```text
Butter/
├── Cargo.toml
├── ui/
│   ├── index.html          # Popup layout
│   ├── styles.css          # Frosted dark-glass Windows 11-inspired styling
│   └── app.js              # Tauri IPC, throttled sliders & browser preview mode
└── src-tauri/
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json
    ├── capabilities/default.json
    ├── icons/
    │   ├── icon.png
    │   └── icon.ico
    └── src/
        ├── main.rs
        ├── lib.rs          # Tray icon, popup anchoring, blur hide, IPC commands
        ├── models.rs       # Shared serde state models
        └── platform/
            ├── mod.rs
            ├── mock.rs     # Stateful preview backend for macOS/Linux
            └── windows/
                ├── mod.rs
                ├── brightness.rs
                ├── audio.rs
                ├── radios.rs
                └── mouse/
                    ├── mod.rs
                    ├── razer.rs
                    ├── logitech.rs
                    ├── corsair.rs
                    ├── steelseries.rs
                    └── generic.rs
```

## Build on Windows

### Prerequisites
- [Rust](https://rustup.rs/) (`x86_64-pc-windows-msvc` recommended — **architecture must match Windows OS** so `Radio::GetRadiosAsync` enumerates Wi-Fi/Bluetooth correctly)
- Visual Studio Build Tools (**Desktop development with C++**)
- Microsoft Edge WebView2 Runtime (pre-installed on Windows 11 and modern Windows 10)

### Run or Build

```powershell
# Run in development mode
cargo run --manifest-path src-tauri/Cargo.toml

# Build a compact release binary (target/release/butter.exe)
cargo build --locked --release --manifest-path src-tauri/Cargo.toml
```

No Node.js or npm step is needed because `ui/` is served directly by Tauri.

*(Optional)* If you want an `.msi` / `.exe` installer via the Tauri CLI:

```powershell
cargo install tauri-cli --version "^2"
cargo tauri build
```

### Packaging the GNU x64 build

For the custom per-user installer, stage the Windows GNU release executable as `.build-tools/portable/Butter.exe` and the matching x64 `WebView2Loader.dll` from the webview2-com-sys build output beside it. Place the [Microsoft Evergreen Bootstrapper](https://developer.microsoft.com/microsoft-edge/webview2/) at `.build-tools/MicrosoftEdgeWebview2Setup.exe`. Create the `dist` directory and run `makensis packaging/Butter.nsi` from the repository root. The portable ZIP contains only the two files inside `portable`.

## Notes on Mouse Vendor APIs

Official consumer SDKs (Razer Chroma SDK, Corsair iCUE SDK) intentionally do **not** expose mouse DPI endpoints — they are limited to RGB lighting and telemetry. Butter therefore talks directly to each mouse over USB HID:

- **Razer Synapse / Corsair iCUE active**: If vendor software keeps overriding DPI or locks the device in software mode, switch the mouse to its onboard/hardware profile (or Device Memory Mode in iCUE) or close the vendor suite.
- **External monitors**: Enable **DDC/CI** in your monitor's on-screen menu so DXVA2 can adjust hardware brightness.

## Preview UI on macOS / Linux

You can open `ui/index.html` directly in a browser (it automatically switches to built-in preview data), or run with Tauri where `src-tauri/src/platform/mock.rs` provides a stateful preview backend.
