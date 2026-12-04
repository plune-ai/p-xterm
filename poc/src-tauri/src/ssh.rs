//! Tauri bridge over `pxterm-ssh`: commands in, `ssh-data:` / `ssh-exit:` events out.

use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use pxterm_ssh::{Auth, ConnectConfig, ConnectError, Event, Session};
use serde::Deserialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};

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
    let auth = if let Some(pw) = config.password.filter(|p| !p.is_empty()) {
        Auth::Password(pw)
    } else if let Some(pem) = config.private_key_pem.filter(|p| !p.is_empty()) {
        Auth::Key { pem, passphrase: config.passphrase.filter(|p| !p.is_empty()) }
    } else {
        return Err(json!({"kind": "error", "message": "password or private key is required"}).to_string());
    };
    let known_hosts = app
        .path()
        .app_config_dir()
        .map_err(|e| json!({"kind": "error", "message": e.to_string()}).to_string())?
        .join("known_hosts");

    let (session, mut events) = pxterm_ssh::connect(ConnectConfig {
        host: config.host,
        port: config.port,
        username: config.username,
        auth,
        known_hosts,
        trust_fingerprint: config.trust_fingerprint,
        connect_timeout: Duration::from_secs(config.connect_timeout_secs.clamp(1, 120)),
        cols: config.cols,
        rows: config.rows,
    })
    .await
    .map_err(|e| ui_error(&e))?;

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
