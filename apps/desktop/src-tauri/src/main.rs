#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton as TrayMouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State, WindowEvent};
use tokio::sync::RwLock;
use wg9s_daemon::{
    execute_macro, foreground_exe_name, set_remap_enabled as daemon_set_remap_enabled,
    start_mouse_hook, sync_remap_from_profile, ActiveRemapState, MouseHookHandle, ProfileManager,
    SharedProfileManager, SharedRemapState,
};
use wg9s_hid::{DiscoveredInterface, HidEndpointProbe};
use wg9s_protocol::{BatteryStatus, MacroDefinition, MouseConfig, Profile};

struct AppState {
    profiles: SharedProfileManager,
    auto_switch_enabled: Arc<AtomicBool>,
    remap_state: SharedRemapState,
    hook_error: Option<String>,
    _mouse_hook: Option<MouseHookHandle>,
}

#[tauri::command]
fn scan_mouse() -> Result<Vec<DiscoveredInterface>, String> {
    wg9s_hid::scan_wg9s_interfaces().map_err(|e| e.to_string())
}

#[tauri::command]
fn probe_hid_io() -> Result<Vec<HidEndpointProbe>, String> {
    wg9s_hid::probe_vendor_hid(150).map_err(|e| e.to_string())
}

#[tauri::command]
fn read_battery() -> Result<BatteryStatus, String> {
    wg9s_hid::read_battery().map_err(|e| e.to_string())
}

#[tauri::command]
async fn apply_hardware_config(state: State<'_, AppState>) -> Result<usize, String> {
    let mouse_cfg = {
        let mgr = state.profiles.read().await;
        mgr.active_profile().mouse.clone()
    };
    tokio::task::spawn_blocking(move || wg9s_hid::apply_mouse_config(&mouse_cfg))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

fn spawn_hardware_sync(cfg: MouseConfig) {
    tokio::task::spawn_blocking(move || {
        let _ = wg9s_hid::apply_mouse_config(&cfg);
    });
}

fn update_tray_tooltip(app: &tauri::AppHandle, p: &Profile) {
    if let Some(tray) = app.tray_by_id("wg9s-tray") {
        let active_dpi = p
            .mouse
            .dpi_stages
            .get(p.mouse.active_dpi_index as usize)
            .map(|s| s.x_dpi)
            .unwrap_or(800);
        let _ = tray.set_tooltip(Some(&format!("FK9S Fantech: {} ({} DPI)", p.name, active_dpi)));
    }
}

fn build_tray_menu(
    app: &tauri::AppHandle,
    profiles: &[Profile],
    active_id: &str,
) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    for p in profiles {
        let label = if p.id == active_id {
            format!("✓ {}", p.name)
        } else {
            format!("   {}", p.name)
        };
        let item = MenuItem::with_id(app, format!("profile:{}", p.id), label, true, None::<&str>)?;
        menu.append(&item)?;
    }
    let sep = PredefinedMenuItem::separator(app)?;
    let show_item = MenuItem::with_id(app, "show", "Show Window", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    menu.append(&sep)?;
    menu.append(&show_item)?;
    menu.append(&quit_item)?;
    Ok(menu)
}

async fn refresh_tray_menu(app: &tauri::AppHandle, profiles_lock: &SharedProfileManager) {
    let (list, active_id) = {
        let mgr = profiles_lock.read().await;
        let list: Vec<Profile> = mgr.list_profiles().into_iter().cloned().collect();
        let active_id = mgr.active_profile_id().to_string();
        (list, active_id)
    };
    if let Some(tray) = app.tray_by_id("wg9s-tray") {
        if let Ok(menu) = build_tray_menu(app, &list, &active_id) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

#[tauri::command]
async fn get_profiles(state: State<'_, AppState>) -> Result<Vec<Profile>, String> {
    let mgr = state.profiles.read().await;
    Ok(mgr.list_profiles().into_iter().cloned().collect())
}

#[tauri::command]
async fn get_active_profile(state: State<'_, AppState>) -> Result<Profile, String> {
    let mgr = state.profiles.read().await;
    Ok(mgr.active_profile().clone())
}

#[tauri::command]
async fn switch_profile(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<Profile, String> {
    let mut mgr = state.profiles.write().await;
    let switched = mgr.switch_to(&profile_id).cloned().map_err(|e| e.to_string())?;
    state
        .auto_switch_enabled
        .store(switched.auto_switch_enabled, Ordering::Relaxed);
    sync_remap_from_profile(&state.remap_state, &switched);
    let _ = mgr.save_to_disk();
    spawn_hardware_sync(switched.mouse.clone());
    update_tray_tooltip(&app, &switched);
    let list: Vec<Profile> = mgr.list_profiles().into_iter().cloned().collect();
    if let Some(tray) = app.tray_by_id("wg9s-tray") {
        if let Ok(menu) = build_tray_menu(&app, &list, &switched.id) {
            let _ = tray.set_menu(Some(menu));
        }
    }
    Ok(switched)
}

#[tauri::command]
async fn upsert_profile(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    profile: Profile,
) -> Result<Profile, String> {
    let mut mgr = state.profiles.write().await;
    let id = profile.id.clone();
    mgr.upsert_profile(profile.clone());
    let active = mgr.switch_to(&id).map_err(|e| e.to_string())?.clone();
    state
        .auto_switch_enabled
        .store(active.auto_switch_enabled, Ordering::Relaxed);
    sync_remap_from_profile(&state.remap_state, &active);
    mgr.save_to_disk().map_err(|e| e.to_string())?;
    spawn_hardware_sync(active.mouse.clone());
    update_tray_tooltip(&app, &active);
    let list: Vec<Profile> = mgr.list_profiles().into_iter().cloned().collect();
    if let Some(tray) = app.tray_by_id("wg9s-tray") {
        if let Ok(menu) = build_tray_menu(&app, &list, &active.id) {
            let _ = tray.set_menu(Some(menu));
        }
    }
    Ok(profile)
}

#[tauri::command]
async fn delete_profile(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<(), String> {
    let mut mgr = state.profiles.write().await;
    mgr.delete_profile(&profile_id).map_err(|e| e.to_string())?;
    let active = mgr.active_profile().clone();
    state
        .auto_switch_enabled
        .store(active.auto_switch_enabled, Ordering::Relaxed);
    sync_remap_from_profile(&state.remap_state, &active);
    mgr.save_to_disk().map_err(|e| e.to_string())?;
    spawn_hardware_sync(active.mouse.clone());
    update_tray_tooltip(&app, &active);
    let list: Vec<Profile> = mgr.list_profiles().into_iter().cloned().collect();
    if let Some(tray) = app.tray_by_id("wg9s-tray") {
        if let Ok(menu) = build_tray_menu(&app, &list, &active.id) {
            let _ = tray.set_menu(Some(menu));
        }
    }
    Ok(())
}

#[tauri::command]
fn get_auto_switch(state: State<'_, AppState>) -> bool {
    state.auto_switch_enabled.load(Ordering::Relaxed)
}

#[tauri::command]
fn set_auto_switch(state: State<'_, AppState>, enabled: bool) -> bool {
    state.auto_switch_enabled.store(enabled, Ordering::Relaxed);
    enabled
}

#[tauri::command]
fn get_remap_enabled(state: State<'_, AppState>) -> bool {
    state
        .remap_state
        .read()
        .map(|g| g.enabled)
        .unwrap_or(false)
}

#[tauri::command]
fn set_remap_enabled(state: State<'_, AppState>, enabled: bool) -> bool {
    daemon_set_remap_enabled(&state.remap_state, enabled);
    enabled
}

#[tauri::command]
fn get_hook_status(state: State<'_, AppState>) -> (bool, Option<String>) {
    (state._mouse_hook.is_some(), state.hook_error.clone())
}

#[tauri::command]
fn get_foreground_app() -> Option<String> {
    foreground_exe_name()
}

#[tauri::command]
async fn test_macro(macro_def: MacroDefinition) -> Result<(), String> {
    tokio::spawn(async move {
        execute_macro(&macro_def).await;
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let config_path = app
                .path()
                .app_config_dir()
                .ok()
                .map(|dir| dir.join("profiles.json"));

            let mut mgr = ProfileManager::new(config_path);
            if mgr.list_profiles().len() == 1 {
                let mut gaming = Profile::default();
                gaming.id = "gaming".to_string();
                gaming.name = "Gaming (Fast Macro)".to_string();
                gaming.mouse.active_dpi_index = 1; // 800 DPI
                mgr.upsert_profile(gaming);
                let _ = mgr.save_to_disk();
            }

            let remap_state: SharedRemapState =
                Arc::new(std::sync::RwLock::new(ActiveRemapState::default()));
            sync_remap_from_profile(&remap_state, mgr.active_profile());

            let (macro_tx, mut macro_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
            let (mouse_hook, hook_error) = match start_mouse_hook(remap_state.clone(), Some(macro_tx)) {
                Ok(h) => (Some(h), None),
                Err(e) => (None, Some(e.to_string())),
            };

            let init_list: Vec<Profile> = mgr.list_profiles().into_iter().cloned().collect();
            let init_active_id = mgr.active_profile_id().to_string();
            let initial_auto_switch = mgr.active_profile().auto_switch_enabled;
            let profiles = Arc::new(RwLock::new(mgr));
            let auto_switch_enabled = Arc::new(AtomicBool::new(initial_auto_switch));

            app.manage(AppState {
                profiles: profiles.clone(),
                auto_switch_enabled: auto_switch_enabled.clone(),
                remap_state: remap_state.clone(),
                hook_error,
                _mouse_hook: mouse_hook,
            });

            // System tray icon: Left-Click cycles active profile; Right-Click lists profiles + Show/Quit
            let tray_menu = build_tray_menu(app.handle(), &init_list, &init_active_id)?;
            let tray_profiles = profiles.clone();
            let tray_remap = remap_state.clone();
            let tray_auto = auto_switch_enabled.clone();
            let menu_profiles = profiles.clone();
            let menu_remap = remap_state.clone();
            let menu_auto = auto_switch_enabled.clone();

            let mut tray_builder = TrayIconBuilder::with_id("wg9s-tray")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .tooltip("FK9S Fantech (Left-click: switch preset)")
                .on_menu_event(move |app, event| {
                    let id = event.id.as_ref();
                    if id == "show" {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    } else if id == "quit" {
                        app.exit(0);
                    } else if let Some(target_id) = id.strip_prefix("profile:") {
                        let target_id = target_id.to_string();
                        let app_handle = app.clone();
                        let profiles_ref = menu_profiles.clone();
                        let remap_ref = menu_remap.clone();
                        let auto_ref = menu_auto.clone();
                        tauri::async_runtime::spawn(async move {
                            let switched = {
                                let mut mgr = profiles_ref.write().await;
                                let res = mgr.switch_to(&target_id).ok().cloned();
                                if res.is_some() {
                                    let _ = mgr.save_to_disk();
                                }
                                res
                            };
                            if let Some(p) = switched {
                                auto_ref.store(p.auto_switch_enabled, Ordering::Relaxed);
                                sync_remap_from_profile(&remap_ref, &p);
                                spawn_hardware_sync(p.mouse.clone());
                                update_tray_tooltip(&app_handle, &p);
                                refresh_tray_menu(&app_handle, &profiles_ref).await;
                                let _ = app_handle.emit("profile-switched", p);
                            }
                        });
                    }
                })
                .on_tray_icon_event(move |tray, event| {
                    if let TrayIconEvent::Click {
                        button: TrayMouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app_handle = tray.app_handle().clone();
                        let profiles_ref = tray_profiles.clone();
                        let remap_ref = tray_remap.clone();
                        let auto_ref = tray_auto.clone();
                        tauri::async_runtime::spawn(async move {
                            let switched = {
                                let mut mgr = profiles_ref.write().await;
                                let ids: Vec<String> =
                                    mgr.list_profiles().into_iter().map(|p| p.id.clone()).collect();
                                if ids.is_empty() {
                                    None
                                } else {
                                    let cur = mgr.active_profile_id().to_string();
                                    let pos = ids.iter().position(|id| id == &cur).unwrap_or(0);
                                    let next_id = &ids[(pos + 1) % ids.len()];
                                    let res = mgr.switch_to(next_id).ok().cloned();
                                    if res.is_some() {
                                        let _ = mgr.save_to_disk();
                                    }
                                    res
                                }
                            };
                            if let Some(p) = switched {
                                auto_ref.store(p.auto_switch_enabled, Ordering::Relaxed);
                                sync_remap_from_profile(&remap_ref, &p);
                                spawn_hardware_sync(p.mouse.clone());
                                update_tray_tooltip(&app_handle, &p);
                                refresh_tray_menu(&app_handle, &profiles_ref).await;
                                let _ = app_handle.emit("profile-switched", p);
                            }
                        });
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            tray_builder.build(app)?;

            // Background macro trigger listener for side-button macro bindings
            let macro_profiles = profiles.clone();
            tauri::async_runtime::spawn(async move {
                while let Some(macro_id) = macro_rx.recv().await {
                    let found = {
                        let mgr = macro_profiles.read().await;
                        mgr.active_profile()
                            .macros
                            .iter()
                            .find(|m| m.id == macro_id)
                            .cloned()
                    };
                    if let Some(macro_def) = found {
                        tokio::spawn(async move {
                            execute_macro(&macro_def).await;
                        });
                    }
                }
            });

            // Background Razer-style active-window watcher
            let handle = app.handle().clone();
            let hook_remap_state = remap_state.clone();
            tauri::async_runtime::spawn(async move {
                let mut last_exe: Option<String> = None;
                loop {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    let current_exe = foreground_exe_name();
                    if current_exe == last_exe {
                        continue;
                    }
                    last_exe = current_exe.clone();

                    if let Some(ref exe) = current_exe {
                        let _ = handle.emit("foreground-app", exe);
                        if auto_switch_enabled.load(Ordering::Relaxed) {
                            let mut mgr = profiles.write().await;
                            let target_id = mgr.match_app(exe).map(|p| p.id.clone());
                            if let Some(id) = target_id {
                                if mgr.active_profile_id() != id {
                                    if let Ok(switched) = mgr.switch_to(&id) {
                                        sync_remap_from_profile(&hook_remap_state, switched);
                                        spawn_hardware_sync(switched.mouse.clone());
                                        let _ = handle.emit("profile-switched", switched.clone());
                                    }
                                }
                            }
                        }
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            scan_mouse,
            probe_hid_io,
            read_battery,
            apply_hardware_config,
            get_profiles,
            get_active_profile,
            switch_profile,
            upsert_profile,
            delete_profile,
            get_auto_switch,
            set_auto_switch,
            get_remap_enabled,
            set_remap_enabled,
            get_hook_status,
            get_foreground_app,
            test_macro,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WG9S desktop app");
}
