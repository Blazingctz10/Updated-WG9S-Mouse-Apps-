const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;

let currentProfile = null;
let autoSaveTimer = null;

const el = (id) => document.getElementById(id);

function setSyncStatus(text) {
  el("sync-status").textContent = text;
}

function setRemapControl(selId, vkId, action) {
  const sel = el(selId);
  const vkInp = el(vkId);
  if (!action || action.type === "Default") {
    sel.value = "Default";
    vkInp.disabled = true;
    return;
  }
  if (action.type === "Disabled") {
    sel.value = "Disabled";
    vkInp.disabled = true;
    return;
  }
  if (action.type === "Key" && action.value) {
    const hex = "0x" + action.value.vk_code.toString(16).toUpperCase().padStart(2, "0");
    const hasPreset = Array.from(sel.options).some((o) => o.value === hex);
    if (hasPreset) {
      sel.value = hex;
      vkInp.value = hex;
      vkInp.disabled = true;
    } else {
      sel.value = "Custom";
      vkInp.value = hex;
      vkInp.disabled = false;
    }
  }
}

function readRemapControl(selId, vkId) {
  const val = el(selId).value;
  if (val === "Default") return { type: "Default" };
  if (val === "Disabled") return { type: "Disabled" };
  const rawHex = val === "Custom" ? el(vkId).value : val;
  const vk = parseInt(rawHex, 16);
  if (!Number.isFinite(vk) || vk <= 0 || vk > 0xffff) {
    return { type: "Default" };
  }
  return { type: "Key", value: { vk_code: vk } };
}

function renderActiveProfile(p) {
  currentProfile = p;
  el("btn-del-profile").disabled = p.id === "default";
  el("linked-apps").value = (p.linked_apps || []).join(", ");

  const bindings = p.bindings || [];
  const findBinding = (btn) => bindings.find(([b]) => b === btn)?.[1];
  setRemapControl("sel-remap-back", "vk-remap-back", findBinding("Back"));
  setRemapControl("sel-remap-forward", "vk-remap-forward", findBinding("Forward"));

  const m = p.mouse;
  el("sel-report-rate").value = m.report_rate;
  el("sel-sensor-mode").value = m.sensor_mode;
  el("rng-debounce").value = m.debounce_ms;
  el("lbl-debounce").textContent = m.debounce_ms;
  el("chk-angle-snap").checked = m.angle_snapping;
  el("chk-ripple").checked = m.ripple_control;

  const dpiBox = el("dpi-stages");
  dpiBox.innerHTML = "";
  m.dpi_stages.forEach((st, idx) => {
    const card = document.createElement("div");
    card.className = "dpi-card" + (idx === m.active_dpi_index ? " active" : "");
    card.innerHTML = `
      <label class="dpi-card-head">
        <input type="radio" name="active-dpi" value="${idx}" ${idx === m.active_dpi_index ? "checked" : ""} />
        <span>Stage ${idx + 1}</span>
      </label>
      <input type="number" min="50" max="12000" step="50" value="${st.x_dpi}" data-dpi-idx="${idx}" />
    `;
    const radio = card.querySelector('input[type="radio"]');
    const num = card.querySelector('input[type="number"]');
    radio.onchange = () => {
      document.querySelectorAll(".dpi-card").forEach((c) => c.classList.remove("active"));
      card.classList.add("active");
      applyCurrentPresetNow();
    };
    num.oninput = () => scheduleAutoApply(300);
    num.onchange = () => applyCurrentPresetNow();
    dpiBox.appendChild(card);
  });
}

function collectProfileEdits() {
  if (!currentProfile) return null;
  const p = structuredClone(currentProfile);
  p.linked_apps = el("linked-apps")
    .value.split(",")
    .map((s) => s.trim())
    .filter(Boolean);

  const m = p.mouse;
  m.report_rate = el("sel-report-rate").value;
  m.sensor_mode = el("sel-sensor-mode").value;
  m.debounce_ms = Number(el("rng-debounce").value);
  m.angle_snapping = el("chk-angle-snap").checked;
  m.ripple_control = el("chk-ripple").checked;

  const checkedDpi = document.querySelector('input[name="active-dpi"]:checked');
  if (checkedDpi) m.active_dpi_index = Number(checkedDpi.value);

  document.querySelectorAll("[data-dpi-idx]").forEach((inp) => {
    const idx = Number(inp.dataset.dpiIdx);
    const val = Math.min(12000, Math.max(50, Number(inp.value) || 800));
    m.dpi_stages[idx].x_dpi = val;
    m.dpi_stages[idx].y_dpi = val;
  });

  const otherBindings = (p.bindings || []).filter(
    ([btn]) => btn !== "Back" && btn !== "Forward"
  );
  otherBindings.push(["Back", readRemapControl("sel-remap-back", "vk-remap-back")]);
  otherBindings.push(["Forward", readRemapControl("sel-remap-forward", "vk-remap-forward")]);
  p.bindings = otherBindings;
  return p;
}

async function applyCurrentPresetNow() {
  clearTimeout(autoSaveTimer);
  if (!invoke || !currentProfile) return;
  const updated = collectProfileEdits();
  if (!updated) return;
  setSyncStatus(`Applying to ${updated.name}...`);
  try {
    currentProfile = await invoke("upsert_profile", { profile: updated });
    setSyncStatus(`Applied to ${currentProfile.name}`);
  } catch (err) {
    setSyncStatus(`Error: ${err}`);
  }
}

function scheduleAutoApply(delayMs = 220) {
  clearTimeout(autoSaveTimer);
  if (currentProfile) {
    setSyncStatus(`Pending (${currentProfile.name})...`);
  }
  autoSaveTimer = setTimeout(applyCurrentPresetNow, delayMs);
}

async function refreshProfiles() {
  if (!invoke) return;
  const [profiles, active] = await Promise.all([
    invoke("get_profiles"),
    invoke("get_active_profile"),
  ]);

  const listEl = el("profile-list");
  listEl.innerHTML = "";
  for (const p of profiles) {
    const btn = document.createElement("button");
    btn.className = "preset-btn" + (p.id === active.id ? " active" : "");
    btn.textContent = p.name;
    btn.onclick = async () => {
      clearTimeout(autoSaveTimer);
      setSyncStatus(`Switching to ${p.name}...`);
      const switched = await invoke("switch_profile", { profileId: p.id });
      renderActiveProfile(switched);
      setSyncStatus(`Applied: ${switched.name}`);
      await refreshProfiles();
    };
    listEl.appendChild(btn);
  }
  renderActiveProfile(active);
}

async function refreshBattery() {
  if (!invoke) return;
  try {
    const bat = await invoke("read_battery");
    const chg = bat.is_charging ? " ⚡" : "";
    el("battery-status").textContent = `${bat.level_percent}% (${bat.voltage_mv} mV)${chg}`;
  } catch {
    el("battery-status").textContent = "-";
  }
}

async function scanMouse() {
  if (!invoke) return;
  const dot = el("device-dot");
  try {
    const devices = await invoke("scan_mouse");
    if (devices.length === 0) {
      dot.classList.remove("online");
      el("device-status").textContent = "Disconnected";
      el("battery-status").textContent = "-";
    } else {
      dot.classList.add("online");
      el("device-status").textContent =
        devices[0].mode === "Wired" ? "Wired USB-C" : "2.4GHz Wireless";
      await refreshBattery();
    }
  } catch (err) {
    dot.classList.remove("online");
    el("device-status").textContent = `Error: ${err}`;
  }
}

// Header & Preset actions
el("btn-scan").onclick = scanMouse;

el("chk-auto-switch").onchange = async (e) => {
  if (invoke) await invoke("set_auto_switch", { enabled: e.target.checked });
};

el("chk-remap-enabled").onchange = async (e) => {
  if (invoke) await invoke("set_remap_enabled", { enabled: e.target.checked });
};

el("btn-add-profile").onclick = async () => {
  if (!invoke || !currentProfile) return;
  const name = el("new-profile-name").value.trim();
  if (!name) return;
  clearTimeout(autoSaveTimer);
  const p = structuredClone(currentProfile);
  p.id = name.toLowerCase().replace(/[^a-z0-9]+/g, "-") + "-" + Date.now().toString(36);
  p.name = name;
  p.linked_apps = [];
  el("new-profile-name").value = "";
  await invoke("upsert_profile", { profile: p });
  await refreshProfiles();
  setSyncStatus(`Created & applied ${name}`);
};

el("btn-del-profile").onclick = async () => {
  if (!invoke || !currentProfile || currentProfile.id === "default") return;
  clearTimeout(autoSaveTimer);
  try {
    await invoke("delete_profile", { profileId: currentProfile.id });
    await refreshProfiles();
    setSyncStatus("Preset deleted");
  } catch (err) {
    setSyncStatus(`Error: ${err}`);
  }
};

// Auto-apply bindings on any Sensor / Remap / Linked-Apps change
el("linked-apps").oninput = () => scheduleAutoApply(350);
el("linked-apps").onchange = applyCurrentPresetNow;
el("sel-report-rate").onchange = applyCurrentPresetNow;
el("sel-sensor-mode").onchange = applyCurrentPresetNow;
el("chk-angle-snap").onchange = applyCurrentPresetNow;
el("chk-ripple").onchange = applyCurrentPresetNow;

el("rng-debounce").oninput = (e) => {
  el("lbl-debounce").textContent = e.target.value;
  scheduleAutoApply(180);
};
el("rng-debounce").onchange = applyCurrentPresetNow;

for (const [selId, vkId] of [
  ["sel-remap-back", "vk-remap-back"],
  ["sel-remap-forward", "vk-remap-forward"],
]) {
  el(selId).onchange = () => {
    el(vkId).disabled = el(selId).value !== "Custom";
    applyCurrentPresetNow();
  };
  el(vkId).oninput = () => scheduleAutoApply(300);
  el(vkId).onchange = applyCurrentPresetNow;
}

if (listen) {
  listen("foreground-app", (ev) => {
    el("fg-app").textContent = ev.payload || "-";
  });
  listen("profile-switched", (ev) => {
    clearTimeout(autoSaveTimer);
    renderActiveProfile(ev.payload);
    setSyncStatus(`Applied: ${ev.payload.name}`);
    refreshProfiles();
  });
}

scanMouse();
refreshProfiles();
if (invoke) {
  invoke("get_remap_enabled").then((enabled) => {
    el("chk-remap-enabled").checked = enabled;
  });
  invoke("get_hook_status").then(([ok, err]) => {
    el("hook-status").textContent = ok
      ? "Hook active"
      : `Hook error: ${err || "unknown"}`;
  });
}
