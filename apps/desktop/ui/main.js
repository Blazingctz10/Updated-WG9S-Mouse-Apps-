const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;

let currentProfile = null;
let selectedRate = "Hz1000";
let isDirty = false;
let bannerTimer = null;

const el = (id) => document.getElementById(id);

const RATE_LABELS = {
  Hz125: "125 Hz",
  Hz250: "250 Hz",
  Hz500: "500 Hz",
  Hz1000: "1000 Hz",
};

const TAB_TITLES = {
  performance: "Performance",
  buttons: "Buttons",
  profiles: "Profiles",
  settings: "Settings",
};

// --- Navigation Tabs ---
function switchTab(tabId) {
  document.querySelectorAll('.nav-btn[role="tab"]').forEach((btn) => {
    btn.setAttribute("aria-selected", String(btn.dataset.tab === tabId));
  });
  Object.keys(TAB_TITLES).forEach((id) => {
    el(`panel-${id}`).classList.toggle("hidden", id !== tabId);
  });
  el("tab-heading").textContent = TAB_TITLES[tabId] || "Performance";
}

document.querySelectorAll('.nav-btn[role="tab"]').forEach((btn) => {
  btn.onclick = () => switchTab(btn.dataset.tab);
});

// --- Theme Switcher (Kuro Dark / Clean Light / System) ---
function applyTheme(scheme) {
  const meta = document.querySelector('meta[name="color-scheme"]');
  if (meta) meta.content = scheme;
  try {
    localStorage.setItem("color-scheme", scheme);
  } catch {}
  document.querySelectorAll("#seg-theme .seg-btn").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.theme === scheme);
  });
}

document.querySelectorAll("#seg-theme .seg-btn").forEach((btn) => {
  btn.onclick = () => applyTheme(btn.dataset.theme);
});

window.addEventListener("storage", (e) => {
  if (e.key === "color-scheme") {
    applyTheme(e.newValue ?? "dark");
  }
});

applyTheme((() => {
  try {
    return localStorage.getItem("color-scheme") ?? "dark";
  } catch {
    return "dark";
  }
})());

// --- Status & Confirmation ---
function setSyncStatus(text) {
  el("sync-status").textContent = text;
}

function showSaveBanner(text) {
  clearTimeout(bannerTimer);
  const banner = el("save-banner");
  el("save-banner-text").textContent = text;
  banner.classList.remove("hidden");
  bannerTimer = setTimeout(() => banner.classList.add("hidden"), 3000);
}

function setDirty(dirty) {
  isDirty = dirty;
  el("btn-save-profile").disabled = !dirty;
  el("btn-discard-profile").disabled = !dirty;
  if (dirty) {
    setSyncStatus("Unsaved changes");
  } else if (currentProfile) {
    setSyncStatus(`Synced: ${currentProfile.name}`);
  }
}

function showConfirm({ text, yesLabel, altLabel, onYes, onAlt }) {
  const bar = el("confirm-bar");
  const yesBtn = el("btn-confirm-yes");
  const altBtn = el("btn-confirm-alt");
  const noBtn = el("btn-confirm-no");

  el("confirm-text").textContent = text;
  yesBtn.textContent = yesLabel || "Confirm";
  if (altLabel && onAlt) {
    altBtn.textContent = altLabel;
    altBtn.classList.remove("hidden");
  } else {
    altBtn.classList.add("hidden");
  }

  bar.classList.remove("hidden");
  const close = () => bar.classList.add("hidden");

  yesBtn.onclick = async () => {
    close();
    await onYes();
  };
  altBtn.onclick = async () => {
    close();
    if (onAlt) await onAlt();
  };
  noBtn.onclick = close;
}

function hideConfirm() {
  el("confirm-bar").classList.add("hidden");
}

function actionLabel(selId, vkId) {
  const sel = el(selId);
  const val = sel.value;
  if (val === "Default") return "Default";
  if (val === "Disabled") return "Disabled";
  if (val === "Custom") return el(vkId).value.toUpperCase();
  const text = sel.options[sel.selectedIndex]?.text || val;
  return text.replace(/\s*\(.*\)$/, "");
}

function updateTelemetryAndCallouts(p) {
  const m = p.mouse;
  const activeStage = m.dpi_stages[m.active_dpi_index] || m.dpi_stages[0];
  el("tel-dpi").textContent = activeStage ? activeStage.x_dpi : "-";
  el("tel-hz").textContent = RATE_LABELS[m.report_rate] || m.report_rate;
  el("tel-db").textContent = `${m.debounce_ms} ms`;

  el("chip-middle").textContent = `M3: ${actionLabel("sel-remap-middle", "vk-remap-middle")}`;
  el("chip-back").textContent = `M4: ${actionLabel("sel-remap-back", "vk-remap-back")}`;
  el("chip-forward").textContent = `M5: ${actionLabel("sel-remap-forward", "vk-remap-forward")}`;
}

function setRateSegmented(rate) {
  selectedRate = rate;
  document.querySelectorAll("#seg-report-rate .seg-btn").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.rate === rate);
  });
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
  hideConfirm();
  el("active-profile-badge").textContent = p.name;
  el("active-preset-title").value = p.name;
  el("btn-del-profile").disabled = p.id === "default";
  el("linked-apps").value = (p.linked_apps || []).join(", ");
  el("chk-remap-enabled").checked = p.remap_enabled !== false;
  el("chk-auto-switch").checked = p.auto_switch_enabled !== false;

  const bindings = p.bindings || [];
  const findBinding = (btn) => bindings.find(([b]) => b === btn)?.[1];
  setRemapControl("sel-remap-middle", "vk-remap-middle", findBinding("Middle"));
  setRemapControl("sel-remap-back", "vk-remap-back", findBinding("Back"));
  setRemapControl("sel-remap-forward", "vk-remap-forward", findBinding("Forward"));

  const m = p.mouse;
  setRateSegmented(m.report_rate);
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
        <span>Stage ${idx + 1}</span>
        <input type="radio" name="active-dpi" value="${idx}" ${idx === m.active_dpi_index ? "checked" : ""} />
      </label>
      <input type="number" min="50" max="12000" step="50" value="${st.x_dpi}" data-dpi-idx="${idx}" />
    `;
    const radio = card.querySelector('input[type="radio"]');
    const num = card.querySelector('input[type="number"]');
    radio.onchange = () => {
      document.querySelectorAll(".dpi-card").forEach((c) => c.classList.remove("active"));
      card.classList.add("active");
      markEdited();
    };
    num.oninput = markEdited;
    dpiBox.appendChild(card);
  });

  updateTelemetryAndCallouts(p);
  setDirty(false);
}

function collectProfileEdits() {
  if (!currentProfile) return null;
  const p = structuredClone(currentProfile);
  const editedName = el("active-preset-title").value.trim();
  if (editedName) p.name = editedName;
  p.linked_apps = el("linked-apps")
    .value.split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  p.remap_enabled = el("chk-remap-enabled").checked;
  p.auto_switch_enabled = el("chk-auto-switch").checked;

  const m = p.mouse;
  m.report_rate = selectedRate;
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
    ([btn]) => btn !== "Back" && btn !== "Forward" && btn !== "Middle"
  );
  otherBindings.push(["Middle", readRemapControl("sel-remap-middle", "vk-remap-middle")]);
  otherBindings.push(["Back", readRemapControl("sel-remap-back", "vk-remap-back")]);
  otherBindings.push(["Forward", readRemapControl("sel-remap-forward", "vk-remap-forward")]);
  p.bindings = otherBindings;
  return p;
}

function markEdited() {
  const draft = collectProfileEdits();
  if (draft) {
    el("active-profile-badge").textContent = draft.name;
    updateTelemetryAndCallouts(draft);
  }
  setDirty(true);
}

async function saveCurrentProfile() {
  if (!invoke || !currentProfile) return false;
  const updated = collectProfileEdits();
  if (!updated) return false;
  setSyncStatus(`Saving: ${updated.name}...`);
  try {
    currentProfile = await invoke("upsert_profile", { profile: updated });
    el("active-profile-badge").textContent = currentProfile.name;
    setDirty(false);
    await refreshProfileListOnly();
    showSaveBanner(`Saved & applied "${currentProfile.name}" to profile, hook, and mouse.`);
    return true;
  } catch (err) {
    setSyncStatus(`Error: ${err}`);
    return false;
  }
}

async function switchToProfile(profileId) {
  if (!invoke) return;
  const switched = await invoke("switch_profile", { profileId });
  renderActiveProfile(switched);
  await refreshProfiles();
  showSaveBanner(`Switched to "${switched.name}" and applied all settings.`);
}

function renderProfileList(profiles, activeId) {
  const listEl = el("profile-list");
  listEl.innerHTML = "";
  for (const p of profiles) {
    const dpi = p.mouse.dpi_stages[p.mouse.active_dpi_index]?.x_dpi ?? 800;
    const hz = RATE_LABELS[p.mouse.report_rate] || p.mouse.report_rate;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "preset-item" + (p.id === activeId ? " active" : "");
    btn.innerHTML = `
      <div class="preset-meta-col">
        <span>${p.name}</span>
        <span class="preset-sub">${dpi} DPI · ${hz}</span>
      </div>
      <span class="preset-dot"></span>
    `;
    btn.onclick = () => {
      if (currentProfile && p.id === currentProfile.id) return;
      if (isDirty) {
        showConfirm({
          text: `Save changes to "${currentProfile.name}" before switching to "${p.name}"?`,
          yesLabel: "Save & Switch",
          altLabel: "Discard & Switch",
          onYes: async () => {
            if (await saveCurrentProfile()) await switchToProfile(p.id);
          },
          onAlt: async () => {
            await switchToProfile(p.id);
          },
        });
      } else {
        switchToProfile(p.id);
      }
    };
    listEl.appendChild(btn);
  }
}

async function refreshProfileListOnly() {
  if (!invoke || !currentProfile) return;
  const profiles = await invoke("get_profiles");
  renderProfileList(profiles, currentProfile.id);
}

async function refreshProfiles() {
  if (!invoke) return;
  const [profiles, active] = await Promise.all([
    invoke("get_profiles"),
    invoke("get_active_profile"),
  ]);
  renderProfileList(profiles, active.id);
  renderActiveProfile(active);
}

async function refreshBattery() {
  if (!invoke) return;
  const batEl = el("battery-status");
  const mvEl = el("battery-mv");
  try {
    const bat = await invoke("read_battery");
    const chg = bat.is_charging ? " CHG" : "";
    batEl.textContent = `${bat.level_percent}%${chg}`;
    batEl.classList.remove("offline");
    batEl.classList.toggle("low", bat.level_percent <= 20);
    mvEl.textContent = `${bat.voltage_mv} mV`;
  } catch {
    batEl.textContent = "-";
    batEl.classList.remove("low");
    batEl.classList.add("offline");
    mvEl.textContent = "- mV";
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
      el("battery-status").classList.add("offline");
      el("battery-mv").textContent = "- mV";
    } else {
      dot.classList.add("online");
      el("device-status").textContent =
        devices[0].mode === "Wired" ? "Wired" : "2.4GHz";
      await refreshBattery();
    }
  } catch (err) {
    dot.classList.remove("online");
    el("device-status").textContent = `Error: ${err}`;
  }
}

function focusSideButton(which) {
  el("svg-btn-middle").classList.toggle("selected", which === "middle");
  el("svg-btn-back").classList.toggle("selected", which === "back");
  el("svg-btn-forward").classList.toggle("selected", which === "forward");
  el("chip-middle").classList.toggle("active", which === "middle");
  el("chip-back").classList.toggle("active", which === "back");
  el("chip-forward").classList.toggle("active", which === "forward");
  const target =
    which === "middle"
      ? "sel-remap-middle"
      : which === "back"
        ? "sel-remap-back"
        : "sel-remap-forward";
  el(target).focus();
}

el("svg-btn-middle").onclick = () => focusSideButton("middle");
el("chip-middle").onclick = () => focusSideButton("middle");
el("svg-btn-back").onclick = () => focusSideButton("back");
el("chip-back").onclick = () => focusSideButton("back");
el("svg-btn-forward").onclick = () => focusSideButton("forward");
el("chip-forward").onclick = () => focusSideButton("forward");

el("btn-scan").onclick = scanMouse;

el("btn-save-profile").onclick = saveCurrentProfile;
el("btn-discard-profile").onclick = () => {
  if (currentProfile) {
    renderActiveProfile(currentProfile);
    showSaveBanner(`Reverted unsaved changes in "${currentProfile.name}".`);
  }
};

el("btn-rename-profile").onclick = () => {
  const inp = el("active-preset-title");
  inp.focus();
  inp.select();
};

el("active-preset-title").onkeydown = (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === "Enter") {
    e.preventDefault();
    saveCurrentProfile();
    e.target.blur();
  }
};

el("btn-add-profile").onclick = async () => {
  if (!invoke || !currentProfile) return;
  const name = el("new-profile-name").value.trim();
  if (!name) return;
  const p = structuredClone(currentProfile);
  p.id = name.toLowerCase().replace(/[^a-z0-9]+/g, "-") + "-" + Date.now().toString(36);
  p.name = name;
  p.linked_apps = [];
  el("new-profile-name").value = "";
  await invoke("upsert_profile", { profile: p });
  await refreshProfiles();
  showSaveBanner(`Created & activated "${name}".`);
};

el("btn-del-profile").onclick = () => {
  if (!invoke || !currentProfile || currentProfile.id === "default") return;
  const targetId = currentProfile.id;
  const targetName = currentProfile.name;
  showConfirm({
    text: `Delete profile "${targetName}"? This cannot be undone.`,
    yesLabel: "Delete Profile",
    onYes: async () => {
      try {
        await invoke("delete_profile", { profileId: targetId });
        await refreshProfiles();
        showSaveBanner(`Deleted profile "${targetName}".`);
      } catch (err) {
        setSyncStatus(`Error: ${err}`);
      }
    },
  });
};

document.querySelectorAll("#seg-report-rate .seg-btn").forEach((btn) => {
  btn.onclick = () => {
    setRateSegmented(btn.dataset.rate);
    markEdited();
  };
});

el("active-preset-title").oninput = markEdited;
el("linked-apps").oninput = markEdited;
el("chk-auto-switch").onchange = markEdited;
el("chk-remap-enabled").onchange = markEdited;
el("sel-sensor-mode").onchange = markEdited;
el("chk-angle-snap").onchange = markEdited;
el("chk-ripple").onchange = markEdited;

el("rng-debounce").oninput = (e) => {
  el("lbl-debounce").textContent = e.target.value;
  el("tel-db").textContent = `${e.target.value} ms`;
  markEdited();
};

for (const [selId, vkId] of [
  ["sel-remap-middle", "vk-remap-middle"],
  ["sel-remap-back", "vk-remap-back"],
  ["sel-remap-forward", "vk-remap-forward"],
]) {
  el(selId).onchange = () => {
    el(vkId).disabled = el(selId).value !== "Custom";
    markEdited();
  };
  el(vkId).oninput = markEdited;
}

if (listen) {
  listen("foreground-app", (ev) => {
    el("fg-app").textContent = ev.payload || "-";
  });
  listen("profile-switched", (ev) => {
    renderActiveProfile(ev.payload);
    refreshProfiles();
  });
  listen("update-available", (ev) => {
    const ver = ev.payload?.version || "new";
    el("update-banner-text").textContent = `Update v${ver} is available.`;
    el("update-banner").classList.remove("hidden");
    el("update-status").textContent = `v${ver} available`;
  });
}

el("btn-dismiss-update").onclick = () => {
  el("update-banner").classList.add("hidden");
};

async function runInstallUpdate() {
  if (!invoke) return;
  el("btn-install-update").disabled = true;
  el("btn-install-update").textContent = "Updating...";
  el("update-status").textContent = "Downloading & installing...";
  try {
    await invoke("install_update");
  } catch (err) {
    el("update-status").textContent = `Update failed: ${err}`;
    el("btn-install-update").disabled = false;
    el("btn-install-update").textContent = "Download & Install";
  }
}

el("btn-install-update").onclick = runInstallUpdate;

el("btn-check-update").onclick = async () => {
  if (!invoke) return;
  el("update-status").textContent = "Checking...";
  try {
    const info = await invoke("check_for_update");
    if (info) {
      el("update-banner-text").textContent = `Update v${info.version} is available.`;
      el("update-banner").classList.remove("hidden");
      el("update-status").textContent = `v${info.version} available`;
    } else {
      el("update-status").textContent = "Up to date";
    }
  } catch (err) {
    el("update-status").textContent = `Check failed: ${err}`;
  }
};

scanMouse();
refreshProfiles();
if (invoke) {
  invoke("get_hook_status").then(([ok, err]) => {
    el("hook-status").textContent = ok
      ? "Hook: active"
      : `Hook error: ${err || "unknown"}`;
  });
}
