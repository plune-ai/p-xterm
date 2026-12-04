//! Saved sessions (pxterm-store) and MobaXterm import into them.

use std::path::Path;

use pxterm_store::Session;
use serde_json::json;
use tauri::State;

use crate::AppState;

fn with_store<T>(
    state: &State<'_, AppState>,
    f: impl FnOnce(&mut pxterm_store::Store) -> std::io::Result<T>,
) -> Result<T, String> {
    let mut guard = state.store.lock().unwrap();
    match guard.as_mut() {
        Ok(store) => f(store).map_err(|e| e.to_string()),
        Err(why) => Err(format!("saved sessions are unavailable: {why}")),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn sessions_list(state: State<'_, AppState>) -> Result<Vec<Session>, String> {
    with_store(&state, |s| Ok(s.sessions().to_vec()))
}

/// Import a MobaXterm file into the saved sessions. With `save_passwords`, the
/// decrypted SSH passwords go to the OS credential store (never to the file).
#[tauri::command(rename_all = "snake_case")]
pub fn sessions_import(
    state: State<'_, AppState>,
    path: String,
    master_password: Option<String>,
    save_passwords: bool,
) -> Result<serde_json::Value, String> {
    let result = pxterm_import::convert::import_mobaxterm(
        Path::new(&path),
        master_password.as_deref().filter(|p| !p.is_empty()),
        None,
        None,
    )
    .map_err(|e| format!("import failed: {e}"))?;

    let (added, skipped) = with_store(&state, |s| s.add_imported(pxterm_store::mobaxterm::sessions(&result)))?;

    let (mut saved, mut undecrypted) = (0, 0);
    if save_passwords {
        for c in &result.credentials {
            let Some((user, host, port)) = pxterm_store::mobaxterm::ssh_password_target(&c.id) else { continue };
            match &c.password {
                Some(pw) => {
                    let account = pxterm_secrets::account(&user, &host, port, "password");
                    if pxterm_secrets::set(&account, pw).is_ok() {
                        saved += 1;
                    }
                }
                None => undecrypted += 1,
            }
        }
    }
    Ok(json!({
        "added": added,
        "skipped": skipped,
        "passwords_saved": saved,
        "passwords_not_decrypted": undecrypted,
    }))
}

#[tauri::command(rename_all = "snake_case")]
pub fn session_touch(state: State<'_, AppState>, id: String) -> Result<(), String> {
    with_store(&state, |s| s.touch(&id))
}
