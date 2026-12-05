//! Tauri bridge over `pxterm-ssh`: commands in, `ssh-data:` / `ssh-exit:` events out.

use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use pxterm_secrets::SecretError;
use pxterm_ssh::{Auth, ConnectConfig, ConnectError, Event, Session};
use serde::Deserialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, State};

use crate::AppState;

#[derive(Deserialize)]
pub struct SshConfig {
    /// Chosen by the UI, so it can listen for events before connecting.
    pub session_id: String,
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    pub username: String,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub private_key_pem: Option<String>,
    #[serde(default)]
    pub passphrase: Option<String>,
    /// Authenticate with the keys of a running SSH agent.
    #[serde(default)]
    pub use_agent: bool,
    /// Keep the typed password / key passphrase in the OS credential store.
    #[serde(default)]
    pub remember_secret: bool,
    /// Fingerprint the user accepted in the host-key dialog.
    #[serde(default)]
    pub trust_fingerprint: Option<String>,
    #[serde(default = "default_timeout")]
    pub connect_timeout_secs: u64,
    #[serde(default = "default_cols")]
    pub cols: u32,
    #[serde(default = "default_rows")]
    pub rows: u32,
}

fn default_port() -> u16 {
    22
}
fn default_timeout() -> u64 {
    10
}
fn default_cols() -> u32 {
    80
}
fn default_rows() -> u32 {
    24
}

/// Errors go to the UI as JSON, so it can open the right dialog.
fn ui_error(e: &ConnectError) -> String {
    let (kind, extra) = match e {
        ConnectError::HostKeyUnknown { algorithm, fingerprint } => {
            ("host_key_unknown", json!({"algorithm": algorithm, "fingerprint": fingerprint}))
        }
        ConnectError::HostKeyChanged { algorithm, fingerprint } => {
            ("host_key_changed", json!({"algorithm": algorithm, "fingerprint": fingerprint}))
        }
        ConnectError::AuthRejected => ("auth_rejected", json!({})),
        ConnectError::Timeout(_) => ("timeout", json!({})),
        ConnectError::Unreachable(_) => ("unreachable", json!({})),
        _ => ("error", json!({})),
    };
    let mut v = extra;
    v["kind"] = json!(kind);
    v["message"] = json!(e.to_string());
    v.to_string()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn ssh_connect(app: AppHandle, state: State<'_, AppState>, config: SshConfig) -> Result<String, String> {
    if state.sessions.lock().unwrap().contains_key(&config.session_id) {
        return Err(json!({"kind": "error", "message": "session id already in use"}).to_string());
    }
    let pw_account = pxterm_secrets::account(&config.username, &config.host, config.port, "password");
    let pp_account = pxterm_secrets::account(&config.username, &config.host, config.port, "passphrase");
    let key = crate::master::key(&state);
    // A saved secret sealed while PXterm is locked: the UI asks for the master password and retries.
    let saved = |account: &str| match pxterm_secrets::get(account, key.as_ref()) {
        Ok(v) => Ok(v),
        Err(SecretError::Locked) => Err(json!({"kind": "master_locked", "message": SecretError::Locked.to_string()}).to_string()),
        Err(_) => Ok(None),
    };
    let typed_password = config.password.filter(|p| !p.is_empty());
    let typed_passphrase = config.passphrase.filter(|p| !p.is_empty());
    let mut from_keychain = false;
    let auth = if config.use_agent {
        Auth::Agent
    } else if let Some(pw) = typed_password.clone() {
        Auth::Password(pw)
    } else if let Some(pem) = config.private_key_pem.filter(|p| !p.is_empty()) {
        let passphrase = match typed_passphrase.clone() {
            Some(p) => Some(p),
            None => saved(&pp_account)?,
        };
        Auth::Key { pem, passphrase }
    } else if let Some(pw) = saved(&pw_account)? {
        from_keychain = true;
        Auth::Password(pw)
    } else {
        return Err(json!({"kind": "error", "message": "enter a password, pick a key, or use the SSH agent"}).to_string());
    };
    let known_hosts = crate::config_dir(&app)
        .map_err(|e| json!({"kind": "error", "message": e}).to_string())?
        .join("known_hosts");

    let (session, mut events) = pxterm_ssh::connect(ConnectConfig {
        host: config.host.clone(),
        port: config.port,
        username: config.username.clone(),
        auth,
        known_hosts,
        trust_fingerprint: config.trust_fingerprint,
        connect_timeout: Duration::from_secs(config.connect_timeout_secs.clamp(1, 120)),
        cols: config.cols,
        rows: config.rows,
    })
    .await
    .map_err(|e| {
        if from_keychain && matches!(e, ConnectError::AuthRejected) {
            return json!({"kind": "auth_rejected", "message": "the password saved in the system keychain was rejected: enter it again"}).to_string();
        }
        ui_error(&e)
    })?;

    // Saved only after a successful login, so a mistyped secret is never kept.
    // Never stored unsealed while the master password is on and PXterm is locked.
    if config.remember_secret {
        if let Ok(key) = crate::master::key_for_write(&app, &state) {
            if let Some(pw) = &typed_password {
                let _ = pxterm_secrets::set(&pw_account, pw, key.as_ref());
            }
            if let Some(pp) = &typed_passphrase {
                let _ = pxterm_secrets::set(&pp_account, pp, key.as_ref());
            }
        }
    }

    let id = config.session_id;
    state.sessions.lock().unwrap().insert(id.clone(), Arc::new(session));

    let sessions = state.sessions.clone();
    let sid = id.clone();
    tauri::async_runtime::spawn(async move {
        // An exit status means the shell ended on purpose; without one the connection dropped.
        let mut clean = false;
        while let Some(ev) = events.recv().await {
            match ev {
                Event::Data(d) => {
                    let b64 = base64::engine::general_purpose::STANDARD.encode(d);
                    let _ = app.emit(&format!("ssh-data:{sid}"), b64);
                }
                Event::ExitStatus(code) => {
                    clean = true;
                    let _ = app.emit(&format!("ssh-exit:{sid}"), json!({"code": code}));
                }
                Event::Closed => break,
            }
        }
        // Ended by the remote side or a dropped connection (not by ssh_disconnect,
        // which removes the session first): forget it and tell the UI how it ended.
        if sessions.lock().unwrap().remove(&sid).is_some() {
            let _ = app.emit(&format!("ssh-closed:{sid}"), json!({"clean": clean}));
        }
    });
    Ok(id)
}

fn session(state: &State<'_, AppState>, id: &str) -> Result<Arc<Session>, String> {
    state
        .sessions
        .lock()
        .unwrap()
        .get(id)
        .cloned()
        .ok_or_else(|| format!("unknown session: {id}"))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn ssh_write(state: State<'_, AppState>, session_id: String, data_b64: String) -> Result<(), String> {
    let data = base64::engine::general_purpose::STANDARD
        .decode(&data_b64)
        .map_err(|e| format!("invalid base64: {e}"))?;
    session(&state, &session_id)?
        .write(&data)
        .await
        .map_err(|e| format!("write failed: {e}"))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn ssh_resize(state: State<'_, AppState>, session_id: String, cols: u32, rows: u32) -> Result<(), String> {
    session(&state, &session_id)?
        .resize(cols, rows)
        .await
        .map_err(|e| format!("resize failed: {e}"))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn ssh_disconnect(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    let s = state.sessions.lock().unwrap().remove(&session_id);
    if let Some(s) = s {
        s.close().await;
    }
    Ok(())
}

/// Forget the password and key passphrase saved for this login.
#[tauri::command(rename_all = "snake_case")]
pub fn secret_forget(username: String, host: String, port: u16) -> Result<(), String> {
    for kind in ["password", "passphrase"] {
        pxterm_secrets::delete(&pxterm_secrets::account(&username, &host, port, kind)).map_err(|e| e.to_string())?;
    }
    Ok(())
}
