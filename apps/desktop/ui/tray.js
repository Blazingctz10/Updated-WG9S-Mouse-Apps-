const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;

const el = (id) => document.getElementById(id);

const RATE_LABELS = {
  Hz125: "125 Hz",
  Hz250: "250 Hz",
  Hz500: "500 Hz",
  Hz1000: "1000 Hz",
};

async function refreshTray() {
  if (!invoke) return;
  try {
    const [profiles, active] = await Promise.all([
      invoke("get_profiles"),
      invoke("get_active_profile"),
    ]);

    const listEl = el("tray-list");
    listEl.innerHTML = "";
    for (const p of profiles) {
      const dpi = p.mouse.dpi_stages[p.mouse.active_dpi_index]?.x_dpi ?? 800;
      const hz = RATE_LABELS[p.mouse.report_rate] || p.mouse.report_rate;
      const btn = document.createElement("button");
      btn.className = "preset-item" + (p.id === active.id ? " active" : "");
      btn.innerHTML = `
        <div class="preset-meta-col">
          <span>${p.name}</span>
          <span class="preset-sub">${dpi} DPI · ${hz}</span>
        </div>
        <span class="preset-dot"></span>
      `;
      btn.onclick = async () => {
        const switched = await invoke("switch_profile", { profileId: p.id });
        await invoke("emit_profile_switched", { profile: switched });
        await refreshTray();
        await invoke("hide_tray_popup");
      };
      listEl.appendChild(btn);
    }
  } catch {
    // ignore transient errors
  }

  try {
    const bat = await invoke("read_battery");
    const batEl = el("tray-bat");
    batEl.textContent = `${bat.level_percent}%${bat.is_charging ? " CHG" : ""}`;
    batEl.classList.remove("offline");
    batEl.classList.toggle("low", bat.level_percent <= 20);
  } catch {
    const batEl = el("tray-bat");
    batEl.textContent = "Offline";
    batEl.classList.remove("low");
    batEl.classList.add("offline");
  }
}

el("btn-tray-open").onclick = async () => {
  if (invoke) await invoke("show_main_window");
};

el("btn-tray-quit").onclick = async () => {
  if (invoke) await invoke("quit_app");
};

if (listen) {
  listen("profile-switched", refreshTray);
  listen("tray-opened", refreshTray);
}

window.addEventListener("storage", (e) => {
  if (e.key === "color-scheme") {
    const meta = document.querySelector('meta[name="color-scheme"]');
    if (meta) meta.content = e.newValue ?? "dark";
  }
});

refreshTray();
