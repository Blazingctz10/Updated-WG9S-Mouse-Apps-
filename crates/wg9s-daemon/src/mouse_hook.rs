//! Low-latency Win32 `WH_MOUSE_LL` hook for remapping WG9S side buttons
//! (`Mouse4` / Back and `Mouse5` / Forward) to keyboard keys, combos, or macros.

use std::sync::{Arc, OnceLock, RwLock};
use tokio::sync::mpsc::UnboundedSender;
use wg9s_protocol::{ButtonAction, MouseButton, Profile};

#[derive(Debug, Clone, Default)]
pub struct ActiveRemapState {
    pub enabled: bool,
    pub back: Option<ButtonAction>,
    pub forward: Option<ButtonAction>,
    pub middle: Option<ButtonAction>,
}

pub type SharedRemapState = Arc<RwLock<ActiveRemapState>>;

static REMAP_STATE: OnceLock<SharedRemapState> = OnceLock::new();
static MACRO_TX: OnceLock<std::sync::Mutex<Option<UnboundedSender<String>>>> = OnceLock::new();

/// Updates the lock-free/low-contention remap state from the active profile.
pub fn sync_remap_from_profile(state: &SharedRemapState, profile: &Profile) {
    let find = |target: MouseButton| {
        profile
            .bindings
            .iter()
            .find(|(btn, _)| *btn == target)
            .map(|(_, action)| action.clone())
    };
    let back = find(MouseButton::Back);
    let forward = find(MouseButton::Forward);
    let middle = find(MouseButton::Middle);

    if let Ok(mut guard) = state.write() {
        guard.enabled = profile.remap_enabled;
        guard.back = back;
        guard.forward = forward;
        guard.middle = middle;
    }
}

/// Enables or disables side-button remapping globally without tearing down the hook.
pub fn set_remap_enabled(state: &SharedRemapState, enabled: bool) {
    if let Ok(mut guard) = state.write() {
        guard.enabled = enabled;
    }
}

/// Resolves which `ButtonAction` applies for a Win32 button (`0` = Middle, `1` = Back/Mouse4, `2` = Forward/Mouse5).
pub fn resolve_xbutton_action(state: &ActiveRemapState, xbutton: u16) -> Option<&ButtonAction> {
    if !state.enabled {
        return None;
    }
    match xbutton {
        0 => state.middle.as_ref(),
        1 => state.back.as_ref(),
        2 => state.forward.as_ref(),
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum HookDecision {
    PassThrough,
    SuppressOnly,
    SendKeys { keys: Vec<u16>, key_up: bool },
    TriggerMacro { macro_id: String },
}

fn decide_action(action: Option<&ButtonAction>, is_down: bool) -> HookDecision {
    match action {
        None | Some(ButtonAction::Default) => HookDecision::PassThrough,
        Some(ButtonAction::Disabled) => HookDecision::SuppressOnly,
        Some(ButtonAction::Key { vk_code }) => HookDecision::SendKeys {
            keys: vec![*vk_code],
            key_up: !is_down,
        },
        Some(ButtonAction::ComboKey { keys }) if !keys.is_empty() => {
            let ordered = if is_down {
                keys.clone()
            } else {
                keys.iter().copied().rev().collect()
            };
            HookDecision::SendKeys {
                keys: ordered,
                key_up: !is_down,
            }
        }
        Some(ButtonAction::Macro { macro_id }) => {
            if is_down {
                HookDecision::TriggerMacro {
                    macro_id: macro_id.clone(),
                }
            } else {
                HookDecision::SuppressOnly
            }
        }
        _ => HookDecision::PassThrough,
    }
}

/// Handle to the running background mouse hook thread. Posts `WM_QUIT` on drop.
pub struct MouseHookHandle {
    #[cfg(windows)]
    thread_id: u32,
    #[cfg(windows)]
    join_handle: Option<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
impl Drop for MouseHookHandle {
    fn drop(&mut self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
        unsafe {
            PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
        }
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

/// Starts the Win32 `WH_MOUSE_LL` hook on a dedicated message-loop thread.
#[cfg(windows)]
pub fn start_mouse_hook(
    state: SharedRemapState,
    macro_tx: Option<UnboundedSender<String>>,
) -> std::io::Result<MouseHookHandle> {
    use std::sync::mpsc::sync_channel;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
        MSG, WH_MOUSE_LL,
    };

    let _ = REMAP_STATE.set(state);
    let tx_cell = MACRO_TX.get_or_init(|| std::sync::Mutex::new(None));
    if let Ok(mut guard) = tx_cell.lock() {
        *guard = macro_tx;
    }

    let (ready_tx, ready_rx) = sync_channel::<std::io::Result<u32>>(1);

    let join_handle = std::thread::Builder::new()
        .name("wg9s-mouse-hook".to_string())
        .spawn(move || unsafe {
            let hmod = GetModuleHandleW(std::ptr::null());
            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_mouse_proc), hmod, 0);
            if hook.is_null() {
                let _ = ready_tx.send(Err(std::io::Error::last_os_error()));
                return;
            }

            let tid = GetCurrentThreadId();
            let _ = ready_tx.send(Ok(tid));

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            UnhookWindowsHookEx(hook);
        })?;

    let thread_id = ready_rx
        .recv()
        .map_err(|_| std::io::Error::other("mouse hook thread exited unexpectedly"))??;

    Ok(MouseHookHandle {
        thread_id,
        join_handle: Some(join_handle),
    })
}

#[cfg(not(windows))]
pub fn start_mouse_hook(
    _state: SharedRemapState,
    _macro_tx: Option<UnboundedSender<String>>,
) -> std::io::Result<MouseHookHandle> {
    Ok(MouseHookHandle {})
}

#[cfg(windows)]
unsafe extern "system" fn low_level_mouse_proc(
    n_code: i32,
    w_param: windows_sys::Win32::Foundation::WPARAM,
    l_param: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, HC_ACTION, LLMHF_INJECTED, MSLLHOOKSTRUCT, WM_MBUTTONDOWN, WM_MBUTTONUP,
        WM_XBUTTONDOWN, WM_XBUTTONUP,
    };

    if n_code != HC_ACTION as i32 {
        return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
    }

    let msg = w_param as u32;
    let is_middle = msg == WM_MBUTTONDOWN || msg == WM_MBUTTONUP;
    let is_xbutton = msg == WM_XBUTTONDOWN || msg == WM_XBUTTONUP;
    if !is_middle && !is_xbutton {
        return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
    }

    let ms = &*(l_param as *const MSLLHOOKSTRUCT);
    // Ignore software-injected events from SendInput to avoid feedback loops.
    if (ms.flags & LLMHF_INJECTED) != 0 {
        return CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param);
    }

    let btn_id = if is_middle {
        0u16
    } else {
        ((ms.mouseData >> 16) & 0xFFFF) as u16
    };
    let is_down = msg == WM_XBUTTONDOWN || msg == WM_MBUTTONDOWN;

    let decision = if let Some(state_lock) = REMAP_STATE.get() {
        if let Ok(state) = state_lock.try_read() {
            decide_action(resolve_xbutton_action(&state, btn_id), is_down)
        } else {
            HookDecision::PassThrough
        }
    } else {
        HookDecision::PassThrough
    };

    match decision {
        HookDecision::PassThrough => CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param),
        HookDecision::SuppressOnly => 1,
        HookDecision::SendKeys { keys, key_up } => {
            for vk in keys {
                crate::send_key_input(vk, key_up);
            }
            1
        }
        HookDecision::TriggerMacro { macro_id } => {
            if let Some(tx_cell) = MACRO_TX.get() {
                if let Ok(guard) = tx_cell.try_lock() {
                    if let Some(tx) = guard.as_ref() {
                        let _ = tx.send(macro_id);
                    }
                }
            }
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_and_decides_side_button_remaps() {
        let mut state = ActiveRemapState {
            enabled: true,
            back: Some(ButtonAction::Key { vk_code: 0x20 }),
            forward: Some(ButtonAction::ComboKey {
                keys: vec![0x11, 0x43],
            }),
            middle: Some(ButtonAction::Disabled),
        };

        assert_eq!(
            decide_action(resolve_xbutton_action(&state, 1), true),
            HookDecision::SendKeys {
                keys: vec![0x20],
                key_up: false
            }
        );
        assert_eq!(
            decide_action(resolve_xbutton_action(&state, 1), false),
            HookDecision::SendKeys {
                keys: vec![0x20],
                key_up: true
            }
        );
        // ComboKey releases in reverse order on key up.
        assert_eq!(
            decide_action(resolve_xbutton_action(&state, 2), false),
            HookDecision::SendKeys {
                keys: vec![0x43, 0x11],
                key_up: true
            }
        );

        state.enabled = false;
        assert_eq!(
            decide_action(resolve_xbutton_action(&state, 1), true),
            HookDecision::PassThrough
        );
    }
}
