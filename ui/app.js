/* Butter — Minimal Windows Taskbar Quick-Controls Popup */
(() => {
  "use strict";

  const tauri = window.__TAURI__?.core;
  const events = window.__TAURI__?.event;
  const isTauri = Boolean(tauri && typeof tauri.invoke === "function");

  const BASE_HEIGHT = 470;
  const APP_ROW_HEIGHT = 44;

  const state = {
    brightness: null,
    audio: null,
    radios: null,
    mouse: null,
    selectedDisplayId: null,
    selectedMouseId: null,
    mixerOpen: false,
  };

  const els = {
    popup: document.getElementById("popup"),
    previewBadge: document.getElementById("preview-badge"),
    refreshBtn: document.getElementById("refresh-btn"),
    wifiToggle: document.getElementById("wifi-toggle"),
    wifiStatus: document.getElementById("wifi-status"),
    btToggle: document.getElementById("bt-toggle"),
    btStatus: document.getElementById("bt-status"),
    displaySelect: document.getElementById("display-select"),
    brightnessSlider: document.getElementById("brightness-slider"),
    brightnessValue: document.getElementById("brightness-value"),
    brightnessHint: document.getElementById("brightness-hint"),
    masterMuteBtn: document.getElementById("master-mute-btn"),
    volIconOn: document.getElementById("vol-icon-on"),
    volIconMuted: document.getElementById("vol-icon-muted"),
    outputDeviceName: document.getElementById("output-device-name"),
    volumeSlider: document.getElementById("volume-slider"),
    volumeValue: document.getElementById("volume-value"),
    mixerToggle: document.getElementById("mixer-toggle"),
    mixerCount: document.getElementById("mixer-count"),
    mixerPanel: document.getElementById("mixer-panel"),
    mixerList: document.getElementById("mixer-list"),
    mouseBrandBadge: document.getElementById("mouse-brand-badge"),
    mouseProtocol: document.getElementById("mouse-protocol"),
    mouseSelect: document.getElementById("mouse-select"),
    dpiSlider: document.getElementById("dpi-slider"),
    dpiValue: document.getElementById("dpi-value"),
    dpiPresets: document.getElementById("dpi-presets"),
    mouseHint: document.getElementById("mouse-hint"),
    toast: document.getElementById("toast"),
  };

  let toastTimer = null;
  function showToast(msg) {
    if (!msg) return;
    els.toast.textContent = msg;
    els.toast.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      els.toast.hidden = true;
    }, 2800);
  }

  function throttle(fn, waitMs) {
    let last = 0;
    let pending = null;
    let timer = null;
    return (...args) => {
      const now = Date.now();
      const remaining = waitMs - (now - last);
      if (remaining <= 0) {
        last = now;
        fn(...args);
      } else {
        pending = args;
        if (!timer) {
          timer = setTimeout(() => {
            last = Date.now();
            timer = null;
            if (pending) {
              const next = pending;
              pending = null;
              fn(...next);
            }
          }, remaining);
        }
      }
    };
  }

  function setSliderFill(input) {
    const min = Number(input.min || 0);
    const max = Number(input.max || 100);
    const val = Number(input.value || 0);
    const pct = max > min ? ((val - min) / (max - min)) * 100 : 0;
    input.style.setProperty("--fill", `${pct.toFixed(1)}%`);
  }

  async function invoke(cmd, args = {}) {
    if (!isTauri) {
      return browserPreviewInvoke(cmd, args);
    }
    return tauri.invoke(cmd, args);
  }

  // Browser preview fallback when opening ui/index.html directly outside Tauri.
  const previewStore = {
    platform: "preview",
    is_mock: true,
    brightness: {
      level: 74,
      supported: true,
      displays: [
        { id: "all", name: "Built-in Display", backend: "wmi", brightness: 74, min: 0, max: 100 },
      ],
      message: "Browser preview mode — run via Tauri on Windows for native APIs",
    },
    audio: {
      master_volume: 62,
      master_muted: false,
      output_device: "Speakers (Realtek Audio)",
      sessions: [
        { id: "chrome", pid: 101, name: "Chrome", volume: 80, muted: false, is_system: false },
        { id: "spotify", pid: 102, name: "Spotify", volume: 52, muted: false, is_system: false },
        { id: "discord", pid: 103, name: "Discord", volume: 90, muted: false, is_system: false },
        { id: "sys", pid: 0, name: "System Sounds", volume: 30, muted: false, is_system: true },
      ],
    },
    radios: {
      wifi: { kind: "wifi", name: "Wi-Fi", enabled: true, available: true, message: null },
      bluetooth: { kind: "bluetooth", name: "Bluetooth", enabled: true, available: true, message: null },
    },
    mouse: {
      active_device_id: "razer-demo",
      installed_suites: ["Razer Synapse"],
      devices: [
        {
          id: "razer-demo",
          name: "Razer Viper V3 Pro",
          brand: "Razer",
          vendor_id: 0x1532,
          product_id: 0x00c0,
          protocol: "Direct HID (90-byte)",
          driver_detected: "Razer Synapse",
          supports_hardware_dpi: true,
          dpi: 1600,
          min_dpi: 100,
          max_dpi: 26000,
          step: 50,
          presets: [400, 800, 1600, 3200],
          message: null,
        },
        {
          id: "sys-ptr",
          name: "Windows Pointer Speed",
          brand: "System",
          vendor_id: 0,
          product_id: 0,
          protocol: "SystemParametersInfo",
          driver_detected: null,
          supports_hardware_dpi: false,
          dpi: 10,
          min_dpi: 1,
          max_dpi: 20,
          step: 1,
          presets: [6, 10, 14, 18],
          message: "Fallback OS sensitivity (1–20)",
        },
      ],
    },
  };

  function browserPreviewInvoke(cmd, args) {
    switch (cmd) {
      case "get_system_state":
        return structuredClone(previewStore);
      case "set_brightness":
        previewStore.brightness.level = args.level;
        return structuredClone(previewStore.brightness);
      case "set_master_volume":
        previewStore.audio.master_volume = args.level;
        if (args.level > 0) previewStore.audio.master_muted = false;
        return structuredClone(previewStore.audio);
      case "set_master_mute":
        previewStore.audio.master_muted = args.muted;
        return structuredClone(previewStore.audio);
      case "get_audio_sessions":
        return structuredClone(previewStore.audio);
      case "set_app_volume": {
        const s = previewStore.audio.sessions.find((x) => x.id === args.sessionId);
        if (s) {
          s.volume = args.level;
          if (args.level > 0) s.muted = false;
        }
        return null;
      }
      case "set_app_mute": {
        const s = previewStore.audio.sessions.find((x) => x.id === args.sessionId);
        if (s) s.muted = args.muted;
        return null;
      }
      case "set_radio_state":
        previewStore.radios[args.kind].enabled = args.enabled;
        return structuredClone(previewStore.radios);
      case "set_mouse_dpi": {
        const d = previewStore.mouse.devices.find((x) => x.id === args.deviceId);
        if (d) d.dpi = args.dpi;
        previewStore.mouse.active_device_id = args.deviceId;
        return structuredClone(previewStore.mouse);
      }
      default:
        return null;
    }
  }

  // Rendering helpers
  function renderRadios(radios) {
    state.radios = radios;
    const apply = (btn, statusEl, item) => {
      btn.disabled = !item.available;
      btn.classList.toggle("active", item.available && item.enabled);
      btn.setAttribute("aria-pressed", String(item.available && item.enabled));
      statusEl.textContent = !item.available ? "Unavailable" : item.enabled ? "On" : "Off";
    };
    apply(els.wifiToggle, els.wifiStatus, radios.wifi);
    apply(els.btToggle, els.btStatus, radios.bluetooth);
  }

  function renderBrightness(b) {
    state.brightness = b;
    els.brightnessSlider.disabled = !b.supported;

    if (b.displays && b.displays.length > 1) {
      els.displaySelect.hidden = false;
      const currentValue = state.selectedDisplayId || "__all__";
      els.displaySelect.innerHTML = "";
      const allOpt = document.createElement("option");
      allOpt.value = "__all__";
      allOpt.textContent = "All displays";
      els.displaySelect.appendChild(allOpt);
      for (const d of b.displays) {
        const opt = document.createElement("option");
        opt.value = d.id;
        opt.textContent = d.name;
        els.displaySelect.appendChild(opt);
      }
      els.displaySelect.value = b.displays.some((d) => d.id === currentValue)
        ? currentValue
        : "__all__";
    } else {
      els.displaySelect.hidden = true;
    }

    const activeDisplay = state.selectedDisplayId
      ? b.displays?.find((d) => d.id === state.selectedDisplayId)
      : null;
    const level = activeDisplay ? activeDisplay.brightness : b.level;
    els.brightnessSlider.value = String(level);
    els.brightnessValue.textContent = b.supported ? `${level}%` : "N/A";
    setSliderFill(els.brightnessSlider);

    if (b.message) {
      els.brightnessHint.textContent = b.message;
      els.brightnessHint.hidden = false;
    } else {
      els.brightnessHint.hidden = true;
    }
  }

  function renderAudio(audio) {
    state.audio = audio;
    els.outputDeviceName.textContent = audio.output_device || "Default Output";
    els.volumeSlider.value = String(audio.master_volume);
    els.volumeSlider.classList.toggle("muted-slider", audio.master_muted);
    els.volumeValue.textContent = audio.master_muted ? "Muted" : `${audio.master_volume}%`;
    els.masterMuteBtn.classList.toggle("muted", audio.master_muted);
    els.volIconOn.hidden = audio.master_muted;
    els.volIconMuted.hidden = !audio.master_muted;
    setSliderFill(els.volumeSlider);

    const sessions = audio.sessions || [];
    els.mixerCount.textContent = String(sessions.length);
    renderAppSessions(sessions);
  }

  function renderAppSessions(sessions) {
    els.mixerList.innerHTML = "";
    if (!sessions.length) {
      const empty = document.createElement("div");
      empty.className = "mixer-empty";
      empty.textContent = "No active app audio streams";
      els.mixerList.appendChild(empty);
      return;
    }

    const sendAppVolume = throttle(async (id, level) => {
      try {
        await invoke("set_app_volume", { sessionId: id, level });
      } catch (e) {
        showToast(String(e));
      }
    }, 45);

    for (const s of sessions) {
      const row = document.createElement("div");
      row.className = "app-row";

      const head = document.createElement("div");
      head.className = "app-row-head";

      const nameGroup = document.createElement("div");
      nameGroup.className = "app-name-group";
      const avatar = document.createElement("span");
      avatar.className = "app-avatar";
      avatar.textContent = (s.name || "?").trim().charAt(0).toUpperCase();
      const name = document.createElement("span");
      name.className = "app-name";
      name.textContent = s.name;
      nameGroup.append(avatar, name);

      const right = document.createElement("div");
      right.className = "app-row-right";
      const pct = document.createElement("span");
      pct.className = "app-pct";
      pct.textContent = s.muted ? "Mute" : `${s.volume}%`;

      const muteBtn = document.createElement("button");
      muteBtn.type = "button";
      muteBtn.className = `app-mute${s.muted ? " muted" : ""}`;
      muteBtn.title = s.muted ? "Unmute" : "Mute";
      muteBtn.innerHTML = s.muted
        ? '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg>'
        : '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/></svg>';

      const slider = document.createElement("input");
      slider.type = "range";
      slider.className = `slider thin${s.muted ? " muted-slider" : ""}`;
      slider.min = "0";
      slider.max = "100";
      slider.step = "1";
      slider.value = String(s.volume);
      setSliderFill(slider);

      slider.addEventListener("input", () => {
        const val = Number(slider.value);
        s.volume = val;
        if (val > 0 && s.muted) {
          s.muted = false;
          muteBtn.classList.remove("muted");
          slider.classList.remove("muted-slider");
        }
        pct.textContent = `${val}%`;
        setSliderFill(slider);
        sendAppVolume(s.id, val);
      });

      muteBtn.addEventListener("click", async () => {
        const next = !s.muted;
        s.muted = next;
        muteBtn.classList.toggle("muted", next);
        slider.classList.toggle("muted-slider", next);
        pct.textContent = next ? "Mute" : `${s.volume}%`;
        try {
          await invoke("set_app_mute", { sessionId: s.id, muted: next });
        } catch (e) {
          showToast(String(e));
        }
      });

      right.append(pct, muteBtn);
      head.append(nameGroup, right);
      row.append(head, slider);
      els.mixerList.appendChild(row);
    }
  }

  function activeMouseDevice() {
    const devices = state.mouse?.devices || [];
    if (!devices.length) return null;
    if (state.selectedMouseId) {
      const found = devices.find((d) => d.id === state.selectedMouseId);
      if (found) return found;
    }
    return (
      devices.find((d) => d.id === state.mouse?.active_device_id) ||
      devices[0]
    );
  }

  function renderMouse(mouse) {
    state.mouse = mouse;
    const devices = mouse?.devices || [];

    if (devices.length > 1) {
      els.mouseSelect.hidden = false;
      els.mouseSelect.innerHTML = "";
      for (const d of devices) {
        const opt = document.createElement("option");
        opt.value = d.id;
        opt.textContent = d.supports_hardware_dpi ? `${d.name}` : d.name;
        els.mouseSelect.appendChild(opt);
      }
    } else {
      els.mouseSelect.hidden = true;
    }

    const dev = activeMouseDevice();
    if (!dev) {
      els.dpiSlider.disabled = true;
      els.mouseBrandBadge.hidden = true;
      els.mouseProtocol.textContent = "No mouse detected";
      els.dpiValue.textContent = "--";
      els.dpiPresets.innerHTML = "";
      els.mouseHint.hidden = true;
      return;
    }

    state.selectedMouseId = dev.id;
    if (!els.mouseSelect.hidden) {
      els.mouseSelect.value = dev.id;
    }

    els.mouseBrandBadge.textContent = dev.brand;
    els.mouseBrandBadge.hidden = false;

    const protoParts = [dev.protocol];
    if (dev.driver_detected) {
      protoParts.push(dev.driver_detected);
    }
    els.mouseProtocol.textContent = protoParts.join(" · ");

    els.dpiSlider.disabled = false;
    els.dpiSlider.min = String(dev.min_dpi);
    els.dpiSlider.max = String(dev.max_dpi);
    els.dpiSlider.step = String(dev.step);
    els.dpiSlider.value = String(dev.dpi);
    setSliderFill(els.dpiSlider);

    els.dpiValue.textContent = dev.supports_hardware_dpi
      ? `${dev.dpi} DPI`
      : `${dev.dpi} / 20`;

    // Preset chips
    els.dpiPresets.innerHTML = "";
    for (const p of dev.presets || []) {
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = `preset-chip${p === dev.dpi ? " active" : ""}`;
      chip.textContent = String(p);
      chip.addEventListener("click", () => applyMouseDpi(p));
      els.dpiPresets.appendChild(chip);
    }

    if (dev.message) {
      els.mouseHint.textContent = dev.message;
      els.mouseHint.hidden = false;
    } else {
      els.mouseHint.hidden = true;
    }
  }

  async function syncPopupHeight() {
    if (!isTauri) return;
    const count = state.audio?.sessions?.length || 1;
    const extraMixer = state.mixerOpen ? Math.min(count * APP_ROW_HEIGHT + 22, 196) : 0;
    const extraMouseSelect = (state.mouse?.devices?.length || 0) > 1 ? 30 : 0;
    const targetH = Math.min(BASE_HEIGHT + extraMixer + extraMouseSelect, 660);
    try {
      await invoke("set_popup_height", { height: targetH });
    } catch {
      // ignore sizing errors in non-desktop previews
    }
  }

  async function refreshAll() {
    els.refreshBtn.classList.add("spinning");
    setTimeout(() => els.refreshBtn.classList.remove("spinning"), 560);
    try {
      const data = await invoke("get_system_state");
      if (!data) return;
      els.previewBadge.hidden = !data.is_mock;
      renderRadios(data.radios);
      renderBrightness(data.brightness);
      renderAudio(data.audio);
      renderMouse(data.mouse);
      syncPopupHeight();
    } catch (e) {
      showToast(String(e));
    }
  }

  // Controls wiring
  const sendBrightness = throttle(async (level) => {
    try {
      await invoke("set_brightness", {
        level,
        displayId: state.selectedDisplayId || null,
      });
    } catch (e) {
      showToast(String(e));
    }
  }, 55);

  els.brightnessSlider.addEventListener("input", () => {
    const val = Number(els.brightnessSlider.value);
    els.brightnessValue.textContent = `${val}%`;
    setSliderFill(els.brightnessSlider);
    sendBrightness(val);
  });

  els.displaySelect.addEventListener("change", () => {
    const v = els.displaySelect.value;
    state.selectedDisplayId = v === "__all__" ? null : v;
    if (state.brightness) renderBrightness(state.brightness);
  });

  const sendMasterVolume = throttle(async (level) => {
    try {
      await invoke("set_master_volume", { level });
    } catch (e) {
      showToast(String(e));
    }
  }, 40);

  els.volumeSlider.addEventListener("input", () => {
    const val = Number(els.volumeSlider.value);
    if (state.audio) {
      state.audio.master_volume = val;
      if (val > 0) state.audio.master_muted = false;
    }
    els.volumeValue.textContent = `${val}%`;
    els.volumeSlider.classList.remove("muted-slider");
    els.masterMuteBtn.classList.remove("muted");
    els.volIconOn.hidden = false;
    els.volIconMuted.hidden = true;
    setSliderFill(els.volumeSlider);
    sendMasterVolume(val);
  });

  els.masterMuteBtn.addEventListener("click", async () => {
    const nextMuted = !(state.audio?.master_muted);
    try {
      const updated = await invoke("set_master_mute", { muted: nextMuted });
      if (updated) renderAudio(updated);
    } catch (e) {
      showToast(String(e));
    }
  });

  els.mixerToggle.addEventListener("click", async () => {
    state.mixerOpen = !state.mixerOpen;
    els.mixerToggle.setAttribute("aria-expanded", String(state.mixerOpen));
    els.mixerPanel.hidden = !state.mixerOpen;
    if (state.mixerOpen) {
      try {
        const audio = await invoke("get_audio_sessions");
        if (audio) renderAudio(audio);
      } catch (e) {
        showToast(String(e));
      }
    }
    await syncPopupHeight();
  });

  async function toggleRadio(kind) {
    const item = state.radios?.[kind];
    if (!item || !item.available) return;
    const next = !item.enabled;
    try {
      const updated = await invoke("set_radio_state", { kind, enabled: next });
      if (updated) renderRadios(updated);
    } catch (e) {
      showToast(String(e));
    }
  }

  els.wifiToggle.addEventListener("click", () => toggleRadio("wifi"));
  els.btToggle.addEventListener("click", () => toggleRadio("bluetooth"));

  const sendMouseDpi = throttle(async (deviceId, dpi) => {
    try {
      const updated = await invoke("set_mouse_dpi", { deviceId, dpi });
      if (updated) {
        state.mouse = updated;
      }
    } catch (e) {
      showToast(String(e));
    }
  }, 60);

  function applyMouseDpi(dpi) {
    const dev = activeMouseDevice();
    if (!dev) return;
    const clamped = Math.max(dev.min_dpi, Math.min(dev.max_dpi, dpi));
    dev.dpi = clamped;
    els.dpiSlider.value = String(clamped);
    setSliderFill(els.dpiSlider);
    els.dpiValue.textContent = dev.supports_hardware_dpi
      ? `${clamped} DPI`
      : `${clamped} / 20`;
    els.dpiPresets.querySelectorAll(".preset-chip").forEach((chip) => {
      chip.classList.toggle("active", Number(chip.textContent) === clamped);
    });
    sendMouseDpi(dev.id, clamped);
  }

  els.dpiSlider.addEventListener("input", () => {
    applyMouseDpi(Number(els.dpiSlider.value));
  });

  els.mouseSelect.addEventListener("change", () => {
    state.selectedMouseId = els.mouseSelect.value;
    if (state.mouse) renderMouse(state.mouse);
  });

  els.refreshBtn.addEventListener("click", refreshAll);

  // Close popup on Escape key
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && isTauri) {
      invoke("hide_popup").catch(() => {});
    }
  });

  // Listen for Rust tray refresh signals
  if (events && typeof events.listen === "function") {
    events.listen("butter://refresh", () => {
      refreshAll();
    });
  }

  // Initial load
  refreshAll();
})();
