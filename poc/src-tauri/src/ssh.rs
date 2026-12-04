//! SSH sessions on top of russh: auth (password / PEM key), PTY shell,
//! channel data bridged to Tauri events.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine;
use russh::client::{self, Handle};
use russh::keys::{PrivateKeyWithHashAlg, PublicKeyOrCertificate, decode_secret_key};
use russh::{Channel, ChannelId};
use serde::Deserialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, State};

use crate::AppState;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Deserialize)]
pub struct SshConfig {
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
    #[serde(default = "default_cols")]
    pub cols: u32,
    #[serde(default = "default_rows")]
    pub rows: u32,
}

fn default_port() -> u16 {
    22
}
fn default_cols() -> u32 {
    80
}
fn default_rows() -> u32 {
    24
}

pub struct SshSession {
    pub handle: Arc<Handle<SshHandler>>,
    pub channel: Arc<Channel<client::Msg>>,
}

fn emit_error(app: &AppHandle, id: &str, message: &str) {
    let _ = app.emit(
        &format!("ssh-error:{id}"),
        json!({"message": message}),
    );
}

pub struct SshHandler {
    app: AppHandle,
    session_id: String,
}

impl client::Handler for SshHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        // POC: accept any host key. TODO: known_hosts verification.
        Ok(true)
    }

    async fn data(
        &mut self,
        _channel: ChannelId,
        data: &[u8],
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        let b64 = base64::engine::general_purpose::STANDARD.encode(data);
        let _ = self.app.emit(&format!("ssh-data:{}", self.session_id), b64);
        Ok(())
    }

    async fn extended_data(
        &mut self,
        _channel: ChannelId,
        _ext: u32,
        data: &[u8],
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        let b64 = base64::engine::general_purpose::STANDARD.encode(data);
        let _ = self.app.emit(&format!("ssh-data:{}", self.session_id), b64);
        Ok(())
    }

    async fn exit_status(
        &mut self,
        _channel: ChannelId,
        exit_status: u32,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        let _ = self.app.emit(
            &format!("ssh-exit:{}", self.session_id),
            json!({"code": exit_status}),
        );
        Ok(())
    }

    async fn channel_eof(
        &mut self,
        _channel: ChannelId,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        let _ = self.app.emit(
            &format!("ssh-exit:{}", self.session_id),
            json!({"code": null}),
        );
        Ok(())
    }

    async fn channel_close(
        &mut self,
        _channel: ChannelId,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        let _ = self.app.emit(
            &format!("ssh-exit:{}", self.session_id),
            json!({"code": null}),
        );
        Ok(())
    }
}

#[tauri::command]
pub async fn ssh_connect(
    app: AppHandle,
    state: State<'_, AppState>,
    config: SshConfig,
) -> Result<String, String> {
    let session_id = format!("s{}", NEXT_ID.fetch_add(1, Ordering::SeqCst));
    let handler = SshHandler {
        app: app.clone(),
        session_id: session_id.clone(),
    };

    let cfg = russh::client::Config::default();
    let mut handle = client::connect(
        Arc::new(cfg),
        (config.host.clone(), config.port),
        handler,
    )
    .await
    .map_err(|e| {
        emit_error(&app, &session_id, &e.to_string());
        format!("connect failed: {e}")
    })?;

    let authed = if let Some(password) = config.password.as_deref().filter(|p| !p.is_empty()) {
        let res = handle
            .authenticate_password(config.username.clone(), password.to_string())
            .await
            .map_err(|e| {
                emit_error(&app, &session_id, &e.to_string());
                format!("password auth failed: {e}")
            })?;
        res.success()
    } else if let Some(pem) = config.private_key_pem.as_deref().filter(|p| !p.is_empty()) {
        let key = decode_secret_key(pem, config.passphrase.as_deref()).map_err(|e| {
            emit_error(&app, &session_id, &e.to_string());
            format!("invalid private key: {e}")
        })?;
        let res = handle
            .authenticate_publickey(
                config.username.clone(),
                PrivateKeyWithHashAlg::new(Arc::new(key), None),
            )
            .await
            .map_err(|e| {
                emit_error(&app, &session_id, &e.to_string());
                format!("key auth failed: {e}")
            })?;
        res.success()
    } else {
        let msg = "password or private_key_pem is required".to_string();
        emit_error(&app, &session_id, &msg);
        return Err(msg);
    };

    if !authed {
        let msg = "authentication failed".to_string();
        emit_error(&app, &session_id, &msg);
        return Err(msg);
    }

    let channel = handle.channel_open_session().await.map_err(|e| {
        emit_error(&app, &session_id, &e.to_string());
        format!("channel open failed: {e}")
    })?;
    channel
        .request_pty(true, "xterm-256color", config.cols, config.rows, 0, 0, &[])
        .await
        .map_err(|e| {
            emit_error(&app, &session_id, &e.to_string());
            format!("pty request failed: {e}")
        })?;
    channel.request_shell(true).await.map_err(|e| {
        emit_error(&app, &session_id, &e.to_string());
        format!("shell request failed: {e}")
    })?;

    state.sessions.lock().unwrap().insert(
        session_id.clone(),
        SshSession {
            handle: Arc::new(handle),
            channel: Arc::new(channel),
        },
    );
    Ok(session_id)
}

#[tauri::command]
pub async fn ssh_write(
    state: State<'_, AppState>,
    session_id: String,
    data_b64: String,
) -> Result<(), String> {
    let data = base64::engine::general_purpose::STANDARD
        .decode(&data_b64)
        .map_err(|e| format!("invalid base64: {e}"))?;
    let channel = state
        .sessions
        .lock()
        .unwrap()
        .get(&session_id)
        .map(|s| s.channel.clone())
        .ok_or_else(|| format!("unknown session: {session_id}"))?;
    channel
        .data_bytes(data)
        .await
        .map_err(|e| format!("write failed: {e}"))
}

#[tauri::command]
pub async fn ssh_resize(
    state: State<'_, AppState>,
    session_id: String,
    cols: u32,
    rows: u32,
) -> Result<(), String> {
    let channel = state
        .sessions
        .lock()
        .unwrap()
        .get(&session_id)
        .map(|s| s.channel.clone())
        .ok_or_else(|| format!("unknown session: {session_id}"))?;
    channel
        .window_change(cols, rows, 0, 0)
        .await
        .map_err(|e| format!("resize failed: {e}"))
}

#[tauri::command]
pub async fn ssh_disconnect(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), String> {
    let session = state.sessions.lock().unwrap().remove(&session_id);
    if let Some(s) = session {
        let _ = s.channel.eof().await;
        let _ = s.channel.close().await;
    }
    Ok(())
}
