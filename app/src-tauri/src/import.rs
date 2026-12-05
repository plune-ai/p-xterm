//! Saved sessions (pxterm-store) and imports into them: MobaXterm, mRemoteNG, CSV, PuTTY.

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

/// Import a sessions file: `.xml` = mRemoteNG, `.csv` = mRemoteNG export or a plain
/// CSV, anything else = MobaXterm. With `save_passwords`, decrypted MobaXterm SSH
/// passwords go to the OS credential store (never to the file).
#[tauri::command(rename_all = "snake_case")]
pub fn sessions_import(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
    master_password: Option<String>,
    save_passwords: bool,
) -> Result<serde_json::Value, String> {
    let ext = Path::new(&path).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    if let Some(ext @ ("xml" | "csv")) = ext.as_deref() {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("import failed: {e}"))?;
        let parsed = if ext == "xml" {
            pxterm_store::mremoteng::from_xml(&text)
        } else {
            pxterm_store::mremoteng::from_csv(&text)
        };
        let sessions = parsed.map_err(|e| format!("import failed: {e}"))?;
        return add(&state, sessions);
    }

    let result = pxterm_import::convert::import_mobaxterm(
        Path::new(&path),
        master_password.as_deref().filter(|p| !p.is_empty()),
        None,
        None,
    )
    .map_err(|e| format!("import failed: {e}"))?;

    let (added, skipped) = with_store(&state, |s| s.add_imported(pxterm_store::mobaxterm::sessions(&result)))?;

    let (mut saved, mut undecrypted) = (0, 0);
    let key = if save_passwords {
        Some(crate::master::key_for_write(&app, &state).map_err(|e| e.to_string())?)
    } else {
        None
    };
    if let Some(key) = key {
        for c in &result.credentials {
            let Some((user, host, port)) = pxterm_store::mobaxterm::ssh_password_target(&c.id) else { continue };
            match &c.password {
                Some(pw) => {
                    let account = pxterm_secrets::account(&user, &host, port, "password");
                    if pxterm_secrets::set(&account, pw, key.as_ref()).is_ok() {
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

/// PuTTY sessions of this Windows user (registry), into the «PuTTY» folder.
#[tauri::command(rename_all = "snake_case")]
pub fn sessions_import_putty(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    #[cfg(windows)]
    {
        let sessions = pxterm_store::putty::from_registry().map_err(|e| format!("import failed: {e}"))?;
        add(&state, sessions)
    }
    #[cfg(not(windows))]
    {
        let _ = state;
        Err("PuTTY sessions are read from the Windows registry; on this system export them to CSV".into())
    }
}

/// Hosts of `~/.ssh/config` (or `PXTERM_SSH_CONFIG`) as suggestions; `exists` marks
/// those already saved (same folder and name), which an import would skip.
#[tauri::command(rename_all = "snake_case")]
pub fn ssh_config_suggestions(state: State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    let path = std::env::var_os("PXTERM_SSH_CONFIG")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(&home).join(".ssh").join("config"));
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    let found = pxterm_store::ssh_config::sessions(&text, &home);
    with_store(&state, |s| {
        Ok(found
            .into_iter()
            .map(|c| {
                let exists = s.sessions().iter().any(|e| e.folder == c.folder && e.name == c.name);
                json!({ "session": c, "exists": exists })
            })
            .collect())
    })
}

/// Add the suggestions the user picked.
#[tauri::command(rename_all = "snake_case")]
pub fn sessions_add(state: State<'_, AppState>, sessions: Vec<Session>) -> Result<serde_json::Value, String> {
    add(&state, sessions)
}

fn add(state: &State<'_, AppState>, sessions: Vec<Session>) -> Result<serde_json::Value, String> {
    let (added, skipped) = with_store(state, |s| s.add_imported(sessions))?;
    Ok(json!({ "added": added, "skipped": skipped, "passwords_saved": 0, "passwords_not_decrypted": 0 }))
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
