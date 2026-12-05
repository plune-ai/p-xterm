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

/// Rename, move to another folder, or pin. Only the given fields change.
#[tauri::command(rename_all = "snake_case")]
pub fn session_edit(
    state: State<'_, AppState>,
    id: String,
    name: Option<String>,
    folder: Option<String>,
    pinned: Option<bool>,
) -> Result<Session, String> {
    let mut guard = state.store.lock().unwrap();
    let store = guard.as_mut().map_err(|why| format!("saved sessions are unavailable: {why}"))?;
    let mut s = store.get(&id).cloned().ok_or("the session no longer exists")?;
    if let Some(name) = name {
        let name = name.trim();
        if name.is_empty() {
            return Err("the name cannot be empty".into());
        }
        s.name = name.to_string();
    }
    if let Some(folder) = folder {
        s.folder = normalize_folder(&folder);
    }
    if let Some(pinned) = pinned {
        s.pinned = pinned;
    }
    store.upsert(s.clone()).map_err(|e| e.to_string())?;
    Ok(s)
}

/// `a\b`, `/a//b/` and ` a / b ` all become `a/b`.
fn normalize_folder(folder: &str) -> String {
    folder
        .split(['/', '\\'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

#[tauri::command(rename_all = "snake_case")]
pub fn session_duplicate(state: State<'_, AppState>, id: String) -> Result<Option<Session>, String> {
    with_store(&state, |s| s.duplicate(&id))
}

/// Returns the removed session so the UI can undo.
#[tauri::command(rename_all = "snake_case")]
pub fn session_delete(state: State<'_, AppState>, id: String) -> Result<Option<Session>, String> {
    with_store(&state, |s| s.delete(&id))
}

/// Puts back a session returned by `session_delete` (undo).
#[tauri::command(rename_all = "snake_case")]
pub fn session_restore(state: State<'_, AppState>, session: Session) -> Result<(), String> {
    with_store(&state, |s| s.upsert(session))
}

#[cfg(test)]
mod tests {
    #[test]
    fn folder_is_normalized() {
        assert_eq!(super::normalize_folder(r" Servers \ Web//prod/ "), "Servers/Web/prod");
        assert_eq!(super::normalize_folder("/"), "");
    }
}
