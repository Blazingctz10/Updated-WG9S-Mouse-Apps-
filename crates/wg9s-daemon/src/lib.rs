//! Low-latency profile switcher, macro engine, and background sync daemon.
//!
//! Designed for instant (<1ms) software profile & macro switching (Razer-style)
//! with Windows foreground-app auto-switching and Win32 `SendInput` macro playback.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use wg9s_protocol::{MacroDefinition, MacroRepeatMode, MacroStep, MouseButton, Profile};

pub mod mouse_hook;

pub use mouse_hook::{
    set_remap_enabled, start_mouse_hook, sync_remap_from_profile, ActiveRemapState,
    MouseHookHandle, SharedRemapState,
};

#[derive(Debug, thiserror::Error)]
pub enum DaemonError {
    #[error("Profile '{0}' not found")]
    ProfileNotFound(String),
    #[error("Cannot delete default profile")]
    CannotDeleteDefault,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Manages all user profiles in RAM for zero-latency switching.
#[derive(Debug)]
pub struct ProfileManager {
    profiles: HashMap<String, Profile>,
    active_profile_id: String,
    storage_path: Option<PathBuf>,
}

impl ProfileManager {
    pub fn new(storage_path: Option<PathBuf>) -> Self {
        let default_profile = Profile::default();
        let default_id = default_profile.id.clone();
        let mut profiles = HashMap::new();
        profiles.insert(default_id.clone(), default_profile);

        let mut mgr = Self {
            profiles,
            active_profile_id: default_id,
            storage_path,
        };
        let _ = mgr.load_from_disk();
        mgr
    }

    pub fn active_profile(&self) -> &Profile {
        &self.profiles[&self.active_profile_id]
    }

    pub fn active_profile_id(&self) -> &str {
        &self.active_profile_id
    }

    pub fn list_profiles(&self) -> Vec<&Profile> {
        let mut list: Vec<&Profile> = self.profiles.values().collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list
    }

    pub fn upsert_profile(&mut self, profile: Profile) {
        self.profiles.insert(profile.id.clone(), profile);
    }

    pub fn delete_profile(&mut self, profile_id: &str) -> Result<(), DaemonError> {
        if profile_id == "default" {
            return Err(DaemonError::CannotDeleteDefault);
        }
        if self.profiles.remove(profile_id).is_none() {
            return Err(DaemonError::ProfileNotFound(profile_id.to_string()));
        }
        if self.active_profile_id == profile_id {
            self.active_profile_id = "default".to_string();
        }
        Ok(())
    }

    /// Switches the active profile in RAM immediately.
    pub fn switch_to(&mut self, profile_id: &str) -> Result<&Profile, DaemonError> {
        if !self.profiles.contains_key(profile_id) {
            return Err(DaemonError::ProfileNotFound(profile_id.to_string()));
        }
        self.active_profile_id = profile_id.to_string();
        Ok(&self.profiles[&self.active_profile_id])
    }

    /// Finds a profile linked to the given foreground process name (e.g. `VALORANT-Win64-Shipping.exe`).
    pub fn match_app(&self, exe_name: &str) -> Option<&Profile> {
        let target = exe_name.to_ascii_lowercase();
        self.profiles.values().find(|p| {
            p.linked_apps
                .iter()
                .any(|app| app.to_ascii_lowercase() == target)
        })
    }

    pub fn load_from_disk(&mut self) -> Result<(), DaemonError> {
        let Some(path) = &self.storage_path else {
            return Ok(());
        };
        if !path.exists() {
            return Ok(());
        }
        let raw = std::fs::read_to_string(path)?;
        #[derive(serde::Deserialize)]
        struct StoredState {
            active_profile_id: String,
            profiles: Vec<Profile>,
        }
        if let Ok(state) = serde_json::from_str::<StoredState>(&raw) {
            for p in state.profiles {
                self.profiles.insert(p.id.clone(), p);
            }
            if self.profiles.contains_key(&state.active_profile_id) {
                self.active_profile_id = state.active_profile_id;
            }
        } else {
            let loaded: Vec<Profile> = serde_json::from_str(&raw)?;
            for p in loaded {
                self.profiles.insert(p.id.clone(), p);
            }
        }
        if !self.profiles.contains_key(&self.active_profile_id) {
            self.active_profile_id = "default".to_string();
        }
        Ok(())
    }

    pub fn save_to_disk(&self) -> Result<(), DaemonError> {
        let Some(path) = &self.storage_path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        #[derive(serde::Serialize)]
        struct StoredState<'a> {
            active_profile_id: &'a str,
            profiles: Vec<&'a Profile>,
        }
        let state = StoredState {
            active_profile_id: &self.active_profile_id,
            profiles: self.profiles.values().collect(),
        };
        let json = serde_json::to_string_pretty(&state)?;
        std::fs::write(path, json)?;
        Ok(())
    }
}

pub type SharedProfileManager = Arc<RwLock<ProfileManager>>;

/// Returns the executable file name (e.g. `notepad.exe`) of the current Windows foreground window.
#[cfg(windows)]
pub fn foreground_exe_name() -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&full)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
    }
}

#[cfg(not(windows))]
pub fn foreground_exe_name() -> Option<String> {
    None
}

/// Executes a macro sequence using Win32 `SendInput` for microsecond-level latency.
pub async fn execute_macro(macro_def: &MacroDefinition) {
    let repeat_count = match macro_def.repeat {
        MacroRepeatMode::Times(n) => n.max(1),
        MacroRepeatMode::WhilePressed | MacroRepeatMode::ToggleUntilPressed => 1,
    };

    for _ in 0..repeat_count {
        for step in &macro_def.steps {
            match *step {
                MacroStep::DelayMs(ms) => {
                    tokio::time::sleep(Duration::from_millis(ms as u64)).await;
                }
                MacroStep::KeyDown { vk_code } => send_key_input(vk_code, false),
                MacroStep::KeyUp { vk_code } => send_key_input(vk_code, true),
                MacroStep::MouseDown { button } => send_mouse_input(button, false),
                MacroStep::MouseUp { button } => send_mouse_input(button, true),
            }
        }
    }
}

#[cfg(windows)]
pub(crate) fn send_key_input(vk_code: u16, key_up: bool) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        MAPVK_VK_TO_VSC,
    };
    let flags = if key_up { KEYEVENTF_KEYUP } else { 0 };
    let scan = unsafe { MapVirtualKeyW(vk_code as u32, MAPVK_VK_TO_VSC) as u16 };
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk_code,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(not(windows))]
pub(crate) fn send_key_input(_vk_code: u16, _key_up: bool) {}

#[cfg(windows)]
fn send_mouse_input(button: MouseButton, up: bool) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    };
    let (flags, mouse_data) = match (button, up) {
        (MouseButton::Left, false) => (MOUSEEVENTF_LEFTDOWN, 0),
        (MouseButton::Left, true) => (MOUSEEVENTF_LEFTUP, 0),
        (MouseButton::Right, false) => (MOUSEEVENTF_RIGHTDOWN, 0),
        (MouseButton::Right, true) => (MOUSEEVENTF_RIGHTUP, 0),
        (MouseButton::Middle, false) => (MOUSEEVENTF_MIDDLEDOWN, 0),
        (MouseButton::Middle, true) => (MOUSEEVENTF_MIDDLEUP, 0),
        (MouseButton::Back, false) => (MOUSEEVENTF_XDOWN, 1),
        (MouseButton::Back, true) => (MOUSEEVENTF_XUP, 1),
        (MouseButton::Forward, false) => (MOUSEEVENTF_XDOWN, 2),
        (MouseButton::Forward, true) => (MOUSEEVENTF_XUP, 2),
        (MouseButton::DpiButton, _) => return,
    };
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: mouse_data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(not(windows))]
fn send_mouse_input(_button: MouseButton, _up: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_profile_switch_and_app_match() {
        let mut mgr = ProfileManager::new(None);
        let mut valo = Profile::default();
        valo.id = "valorant".into();
        valo.name = "Valorant".into();
        valo.linked_apps = vec!["VALORANT-Win64-Shipping.exe".into()];
        mgr.upsert_profile(valo);

        let matched = mgr.match_app("valorant-win64-shipping.exe").unwrap();
        assert_eq!(matched.id, "valorant");

        let active = mgr.switch_to("valorant").unwrap();
        assert_eq!(active.name, "Valorant");
    }
}
