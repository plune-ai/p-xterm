//! Optional master password over the OS keychain (WBS 4.2.2.2) and the lock
//! that follows the OS session (4.2.2.3). The key lives only in memory:
//! `AppState.master` is `Some` while PXterm is unlocked.

use std::path::PathBuf;

use pxterm_secrets::master::MasterFile;
use pxterm_secrets::{MasterKey, SecretError};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::AppState;

fn path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::config_dir(app)?.join("master.json"))
}

fn load(app: &AppHandle) -> Result<Option<MasterFile>, String> {
    MasterFile::load(&path(app)?).map_err(|e| e.to_string())
}

pub fn enabled(app: &AppHandle) -> bool {
    path(app).map(|p| p.exists()).unwrap_or(false)
}

/// The key to store a new secret with. `Err` when the master password is on
/// but PXterm is locked: the secret must not be written unsealed.
pub fn key_for_write(app: &AppHandle, state: &AppState) -> Result<Option<MasterKey>, SecretError> {
    let key = state.master.lock().unwrap().clone();
    if key.is_none() && enabled(app) {
        return Err(SecretError::Locked);
    }
    Ok(key)
}

pub fn key(state: &AppState) -> Option<MasterKey> {
    state.master.lock().unwrap().clone()
}

/// Accounts that may hold a secret: the keychain index, plus the logins of
/// saved sessions (secrets written before the index existed).
fn known_accounts(state: &AppState) -> Vec<String> {
    let mut all = pxterm_secrets::accounts().unwrap_or_default();
    if let Ok(store) = state.store.lock().unwrap().as_ref() {
        for s in store.sessions() {
            if let (Some(user), Some(host)) = (&s.user, &s.host) {
                for kind in ["password", "passphrase"] {
                    all.push(pxterm_secrets::account(user, host, s.port.unwrap_or(22), kind));
                }
            }
        }
    }
    all.sort();
    all.dedup();
    all
}

#[tauri::command(rename_all = "snake_case")]
pub fn master_status(app: AppHandle, state: State<'_, AppState>) -> serde_json::Value {
    json!({ "enabled": enabled(&app), "unlocked": key(&state).is_some() })
}

/// Turn it on: every secret PXterm has saved is sealed with the new key.
#[tauri::command(rename_all = "snake_case")]
pub fn master_enable(app: AppHandle, state: State<'_, AppState>, password: String) -> Result<usize, String> {
    if enabled(&app) {
        return Err("the master password is already on".into());
    }
    let (file, new_key) = MasterFile::create(&password).map_err(|e| e.to_string())?;
    // File first: if sealing stops halfway, the key can still open what was sealed.
    file.save(&path(&app)?).map_err(|e| e.to_string())?;
    *state.master.lock().unwrap() = Some(new_key.clone());
    pxterm_secrets::reseal(&known_accounts(&state), None, Some(&new_key)).map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
pub fn master_unlock(app: AppHandle, state: State<'_, AppState>, password: String) -> Result<(), String> {
    let file = load(&app)?.ok_or("the master password is off")?;
    let key = file.unlock(&password).map_err(|e| e.to_string())?.ok_or("wrong master password")?;
    *state.master.lock().unwrap() = Some(key);
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub fn master_lock(app: AppHandle, state: State<'_, AppState>) {
    *state.master.lock().unwrap() = None;
    let _ = app.emit("master-locked", ());
}

/// Turn it off: needs the password; every sealed secret is stored plain again.
#[tauri::command(rename_all = "snake_case")]
pub fn master_disable(app: AppHandle, state: State<'_, AppState>, password: String) -> Result<usize, String> {
    let file = load(&app)?.ok_or("the master password is off")?;
    let key = file.unlock(&password).map_err(|e| e.to_string())?.ok_or("wrong master password")?;
    let n = pxterm_secrets::reseal(&known_accounts(&state), Some(&key), None).map_err(|e| e.to_string())?;
    std::fs::remove_file(path(&app)?).map_err(|e| e.to_string())?;
    *state.master.lock().unwrap() = None;
    Ok(n)
}

/// OS session lock (4.2.2.3): forget the key; on unlock ask for it again.
/// Windows only, as in MobaXterm (`WM_WTSSESSION_CHANGE`).
// ponytail: macOS (com.apple.screenIsLocked) and Linux (logind Lock) when those builds ship.
fn on_session_change(app: &AppHandle, locked: bool) {
    if !enabled(app) {
        return;
    }
    if locked {
        *app.state::<AppState>().master.lock().unwrap() = None;
        let _ = app.emit("master-locked", ());
    } else {
        let _ = app.emit("master-unlock-needed", ());
    }
}

#[cfg(windows)]
pub fn watch_os_lock(app: &AppHandle) {
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK};

    static APP: OnceLock<AppHandle> = OnceLock::new();

    unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
        if msg == WM_WTSSESSION_CHANGE {
            let locked = match wp as u32 {
                WTS_SESSION_LOCK => Some(true),
                WTS_SESSION_UNLOCK => Some(false),
                _ => None,
            };
            if let (Some(locked), Some(app)) = (locked, APP.get()) {
                on_session_change(app, locked);
            }
        }
        unsafe { DefSubclassProc(h, msg, wp, lp) }
    }

    let Some(window) = app.get_webview_window("main") else { return };
    let Ok(hwnd) = window.hwnd() else { return };
    let _ = APP.set(app.clone());
    let hwnd = hwnd.0 as HWND;
    unsafe {
        SetWindowSubclass(hwnd, Some(proc), 1, 0);
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
    }
}

#[cfg(not(windows))]
pub fn watch_os_lock(_app: &AppHandle) {
    let _ = on_session_change; // used on Windows
}
