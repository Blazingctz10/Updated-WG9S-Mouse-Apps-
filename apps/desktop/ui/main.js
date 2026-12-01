const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;

let currentProfile = null;

const el = (id) => document.getElementById(id);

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
    const div = document.createElement("div");
    div.className = "dpi-item" + (idx === m.active_dpi_index ? " active" : "");
    div.innerHTML = `
      <label class="row" style="font-size:11px;">
        <input type="radio" name="active-dpi" value="${idx}" ${idx === m.active_dpi_index ? "checked" : ""} />
        Stage ${idx + 1}
      </label>
      <input type="number" min="50" max="12000" step="50" value="${st.x_dpi}" data-dpi-idx="${idx}" />
    `;
    dpiBox.appendChild(div);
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
    btn.className = "profile-btn" + (p.id === active.id ? " active" : "");
    btn.textContent = p.name;
    btn.onclick = async () => {
      const updated = await invoke("switch_profile", { profileId: p.id });
      renderActiveProfile(updated);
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
    const chg = bat.is_charging ? " (Charging)" : "";
    el("battery-status").textContent = `${bat.level_percent}% (${bat.voltage_mv} mV)${chg}`;
  } catch {
    el("battery-status").textContent = "-";
  }
}

async function scanMouse() {
  if (!invoke) return;
  try {
    const devices = await invoke("scan_mouse");
    if (devices.length === 0) {
      el("device-status").textContent = "Disconnected (VID 0x3554 not found)";
      el("battery-status").textContent = "-";
    } else {
      el("device-status").textContent = `${devices[0].mode} (PID 0x${devices[0].product_id
        .toString(16)
        .toUpperCase()}, ${devices.length} HID interfaces)`;
      await refreshBattery();
    }
  } catch (err) {
    el("device-status").textContent = `Error: ${err}`;
  }
}

el("btn-scan").onclick = scanMouse;
el("rng-debounce").oninput = (e) => (el("lbl-debounce").textContent = e.target.value);

el("chk-auto-switch").onchange = async (e) => {
  if (invoke) await invoke("set_auto_switch", { enabled: e.target.checked });
};

el("chk-remap-enabled").onchange = async (e) => {
  if (invoke) await invoke("set_remap_enabled", { enabled: e.target.checked });
};

for (const [selId, vkId] of [
  ["sel-remap-back", "vk-remap-back"],
  ["sel-remap-forward", "vk-remap-forward"],
]) {
  el(selId).onchange = () => {
    el(vkId).disabled = el(selId).value !== "Custom";
  };
}

async function saveCurrentProfile() {
  if (!invoke) return;
  const updated = collectProfileEdits();
  if (!updated) return;
  await invoke("upsert_profile", { profile: updated });
  await refreshProfiles();
}

el("btn-save-profile").onclick = saveCurrentProfile;
el("btn-apply-remap").onclick = saveCurrentProfile;

el("btn-apply-hw").onclick = async () => {
  if (!invoke) return;
  el("hw-sync-status").textContent = "Syncing to mouse...";
  try {
    await saveCurrentProfile();
    const count = await invoke("apply_hardware_config");
    el("hw-sync-status").textContent = `Synced (${count} HID packets ACKed)`;
  } catch (err) {
    el("hw-sync-status").textContent = `Saved locally (${err})`;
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
};

el("btn-del-profile").onclick = async () => {
  if (!invoke || !currentProfile) return;
  try {
    await invoke("delete_profile", { profileId: currentProfile.id });
    await refreshProfiles();
  } catch (err) {
    alert(err);
  }
};

el("btn-test-macro").onclick = async () => {
  if (!invoke) return;
  const vk = parseInt(el("macro-vk").value, 16) || 0x20;
  const times = Math.max(1, Number(el("macro-repeat").value) || 1);
  el("macro-status").textContent = "Waiting 2 seconds... focus Notepad now!";
  setTimeout(async () => {
    await invoke("test_macro", {
      macroDef: {
        id: "test",
        name: el("macro-name").value,
        repeat: { Times: times },
        steps: [
          { KeyDown: { vk_code: vk } },
          { DelayMs: 25 },
          { KeyUp: { vk_code: vk } },
          { DelayMs: 50 },
        ],
      },
    });
    el("macro-status").textContent = `Sent macro (${times}x VK 0x${vk.toString(16).toUpperCase()})!`;
  }, 2000);
};

if (listen) {
  listen("foreground-app", (ev) => {
    el("fg-app").textContent = ev.payload || "-";
  });
  listen("profile-switched", (ev) => {
    renderActiveProfile(ev.payload);
    refreshProfiles();
  });
}

el("btn-probe-hid").onclick = async () => {
  if (!invoke) return;
  el("hid-probe-out").textContent = "Probing vendor HID endpoints...";
  try {
    const res = await invoke("probe_hid_io");
    el("hid-probe-out").textContent = res
      .map(
        (r) =>
          `UP 0x${r.usage_page.toString(16).toUpperCase()} / U 0x${r.usage
            .toString(16)
            .toUpperCase()}: opened=${r.opened}, bytes=${r.bytes_read}` +
          (r.sample_hex ? ` [${r.sample_hex}]` : "") +
          (r.error ? ` (${r.error})` : "")
      )
      .join(" | ");
  } catch (err) {
    el("hid-probe-out").textContent = `Error: ${err}`;
  }
};

const testBox = el("input-test-box");
const inputLog = el("input-log");
const btnNames = ["Left (0)", "Middle (1)", "Right (2)", "Side Back / Mouse4 (3)", "Side Forward / Mouse5 (4)"];

testBox.addEventListener("contextmenu", (e) => e.preventDefault());
testBox.addEventListener("mousedown", (e) => {
  e.preventDefault();
  testBox.focus();
  inputLog.textContent = `MouseDown: ${btnNames[e.button] || "Button " + e.button}`;
});
testBox.addEventListener("mouseup", (e) => {
  e.preventDefault();
  inputLog.textContent = `MouseUp: ${btnNames[e.button] || "Button " + e.button}`;
});
testBox.addEventListener("wheel", (e) => {
  e.preventDefault();
  inputLog.textContent = `Wheel: ${e.deltaY < 0 ? "Scroll Up" : "Scroll Down"}`;
});
testBox.addEventListener("keydown", (e) => {
  e.preventDefault();
  inputLog.textContent = `KeyDown: ${e.key} (code=${e.code}, keyCode=${e.keyCode})`;
});

scanMouse();
refreshProfiles();
if (invoke) {
  invoke("get_remap_enabled").then((enabled) => {
    el("chk-remap-enabled").checked = enabled;
  });
  invoke("get_hook_status").then(([ok, err]) => {
    el("hook-status").textContent = ok
      ? "Hook active (WH_MOUSE_LL)"
      : `Hook error: ${err || "unknown"}`;
  });
}
