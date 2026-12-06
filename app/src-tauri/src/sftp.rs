//! SFTP operations via russh-sftp, reusing the SSH connection of a live
//! terminal session (a second channel with the "sftp" subsystem).
//!
//! Transfers run in chunks so they can report progress and stop on cancel:
//! `AppState.transfers` holds one flag per transfer id, `sftp_transfer_cancel`
//! sets it, and a cancelled download removes the partial local file (a
//! cancelled upload removes the remote one), so cancel never leaves a file
//! that looks complete.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};

use russh_sftp::client::SftpSession;
use russh_sftp::protocol::OpenFlags;
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::AppState;

const CHUNK: usize = 256 * 1024;
const PROGRESS_EVERY_MS: u128 = 100;

#[derive(Serialize)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: u64,
}

async fn open_sftp(state: &State<'_, AppState>, session_id: &str) -> Result<SftpSession, String> {
    let session = state
        .sessions
        .lock()
        .unwrap()
        .get(session_id)
        .cloned()
        .ok_or_else(|| format!("unknown session: {session_id}"))?;
    let channel = session
        .handle()
        .channel_open_session()
        .await
        .map_err(|e| format!("channel open failed: {e}"))?;
    channel
        .request_subsystem(true, "sftp")
        .await
        .map_err(|e| format!("sftp subsystem failed: {e}"))?;
    SftpSession::new(channel.into_stream())
        .await
        .map_err(|e| format!("sftp init failed: {e}"))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_list(
    state: State<'_, AppState>,
    session_id: String,
    path: String,
) -> Result<Vec<FileEntry>, String> {
    let sftp = open_sftp(&state, &session_id).await?;
    let read_dir = sftp
        .read_dir(&path)
        .await
        .map_err(|e| format!("read_dir failed: {e}"))?;
    let mut entries = Vec::new();
    for entry in read_dir {
        let md = entry.metadata();
        let mtime = md
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        entries.push(FileEntry {
            name: entry.file_name().to_string(),
            is_dir: md.is_dir(),
            size: md.len(),
            mtime,
        });
    }
    let _ = sftp.close().await;
    Ok(entries)
}

/// The canonical path of `.` on the server — the login directory. The SFTP
/// panel uses it as the starting point of follow-terminal mode.
#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_home(state: State<'_, AppState>, session_id: String) -> Result<String, String> {
    let sftp = open_sftp(&state, &session_id).await?;
    let home = sftp
        .canonicalize(".")
        .await
        .map_err(|e| format!("canonicalize failed: {e}"))?;
    let _ = sftp.close().await;
    Ok(home)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_mkdir(state: State<'_, AppState>, session_id: String, path: String) -> Result<(), String> {
    let sftp = open_sftp(&state, &session_id).await?;
    let r = sftp
        .create_dir(&path)
        .await
        .map_err(|e| format!("mkdir failed: {e}"));
    let _ = sftp.close().await;
    r
}

#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_rename(
    state: State<'_, AppState>,
    session_id: String,
    from: String,
    to: String,
) -> Result<(), String> {
    let sftp = open_sftp(&state, &session_id).await?;
    let r = sftp
        .rename(&from, &to)
        .await
        .map_err(|e| format!("rename failed: {e}"));
    let _ = sftp.close().await;
    r
}

/// Removes a file, or a directory with everything in it (depth-first).
#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_remove(
    state: State<'_, AppState>,
    session_id: String,
    path: String,
    is_dir: bool,
) -> Result<(), String> {
    let sftp = open_sftp(&state, &session_id).await?;
    let r = if is_dir {
        remove_dir_all(&sftp, &path).await
    } else {
        sftp.remove_file(&path).await.map_err(|e| format!("remove failed: {e}"))
    };
    let _ = sftp.close().await;
    r
}

async fn remove_dir_all(sftp: &SftpSession, path: &str) -> Result<(), String> {
    let read_dir = sftp
        .read_dir(path)
        .await
        .map_err(|e| format!("read_dir failed: {e}"))?;
    for entry in read_dir {
        let name = entry.file_name().to_string();
        if name == "." || name == ".." {
            continue;
        }
        let child = format!("{}/{}", path.trim_end_matches('/'), name);
        if entry.metadata().is_dir() {
            Box::pin(remove_dir_all(sftp, &child)).await?;
        } else {
            sftp.remove_file(&child).await.map_err(|e| format!("remove failed: {e}"))?;
        }
    }
    sftp.remove_dir(path).await.map_err(|e| format!("rmdir failed: {e}"))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_chmod(
    state: State<'_, AppState>,
    session_id: String,
    path: String,
    mode: u32,
) -> Result<(), String> {
    let sftp = open_sftp(&state, &session_id).await?;
    let perms = russh_sftp::protocol::FileAttributes {
        permissions: Some(mode),
        ..Default::default()
    };
    let r = sftp
        .set_metadata(&path, perms)
        .await
        .map_err(|e| format!("chmod failed: {e}"));
    let _ = sftp.close().await;
    r
}

// --- Transfers with progress and cancel ---

fn emit_progress(app: &AppHandle, id: &str, state: &str, done: u64, total: u64, started: Instant) {
    let secs = started.elapsed().as_secs_f64();
    let rate = if secs > 0.0 { (done as f64 / secs) as u64 } else { 0 };
    let _ = app.emit(
        &format!("sftp-transfer:{id}"),
        json!({"state": state, "done": done, "total": total, "rate": rate}),
    );
}

fn cancel_flag(state: &State<'_, AppState>, transfer_id: &str) -> Arc<std::sync::atomic::AtomicBool> {
    let mut map = state.transfers.lock().unwrap();
    map.entry(transfer_id.to_string()).or_default().clone()
}

fn clear_cancel(state: &State<'_, AppState>, transfer_id: &str) {
    state.transfers.lock().unwrap().remove(transfer_id);
}

#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_transfer_cancel(state: State<'_, AppState>, transfer_id: String) -> Result<(), String> {
    if let Some(flag) = state.transfers.lock().unwrap().get(&transfer_id) {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_download(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    transfer_id: String,
    remote: String,
    local: String,
) -> Result<(), String> {
    let cancel = cancel_flag(&state, &transfer_id);
    let started = Instant::now();
    let result = download_inner(&app, &state, &session_id, &transfer_id, &remote, &local, &cancel, started).await;
    clear_cancel(&state, &transfer_id);
    match result {
        Ok(()) => Ok(()),
        Err(e) if e == "cancelled" => {
            // Never leave a partial file that looks complete.
            let _ = tokio::fs::remove_file(&local).await;
            emit_progress(&app, &transfer_id, "cancelled", 0, 0, started);
            Err(e)
        }
        Err(e) => {
            emit_progress(&app, &transfer_id, "error", 0, 0, started);
            Err(e)
        }
    }
}

async fn download_inner(
    app: &AppHandle,
    state: &State<'_, AppState>,
    session_id: &str,
    transfer_id: &str,
    remote: &str,
    local: &str,
    cancel: &std::sync::atomic::AtomicBool,
    started: Instant,
) -> Result<(), String> {
    let sftp = open_sftp(state, session_id).await?;
    let total = sftp.metadata(remote).await.map(|m| m.len()).unwrap_or(0);
    let mut src = sftp.open(remote).await.map_err(|e| format!("open remote failed: {e}"))?;
    let mut dst = tokio::fs::File::create(local)
        .await
        .map_err(|e| format!("open local failed: {e}"))?;
    emit_progress(app, transfer_id, "running", 0, total, started);
    let mut buf = vec![0u8; CHUNK];
    let mut done = 0u64;
    let mut last_emit = Instant::now();
    let result = loop {
        if cancel.load(Ordering::Relaxed) {
            break Err("cancelled".to_string());
        }
        match src.read(&mut buf).await {
            Ok(0) => break Ok(()),
            Ok(n) => {
                if let Err(e) = dst.write_all(&buf[..n]).await {
                    break Err(format!("write failed: {e}"));
                }
                done += n as u64;
                if last_emit.elapsed().as_millis() >= PROGRESS_EVERY_MS {
                    emit_progress(app, transfer_id, "running", done, total, started);
                    last_emit = Instant::now();
                }
            }
            Err(e) => break Err(format!("read failed: {e}")),
        }
    };
    let _ = dst.flush().await;
    let _ = sftp.close().await;
    if result.is_ok() {
        emit_progress(app, transfer_id, "done", done, total, started);
    }
    result
}

#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_upload(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    transfer_id: String,
    local: String,
    remote: String,
) -> Result<(), String> {
    let cancel = cancel_flag(&state, &transfer_id);
    let started = Instant::now();
    let result = upload_inner(&app, &state, &session_id, &transfer_id, &local, &remote, &cancel, started).await;
    clear_cancel(&state, &transfer_id);
    match result {
        Ok(()) => Ok(()),
        Err(e) if e == "cancelled" => {
            // Best effort: drop the partial remote file.
            if let Ok(sftp) = open_sftp(&state, &session_id).await {
                let _ = sftp.remove_file(&remote).await;
                let _ = sftp.close().await;
            }
            emit_progress(&app, &transfer_id, "cancelled", 0, 0, started);
            Err(e)
        }
        Err(e) => {
            emit_progress(&app, &transfer_id, "error", 0, 0, started);
            Err(e)
        }
    }
}

async fn upload_inner(
    app: &AppHandle,
    state: &State<'_, AppState>,
    session_id: &str,
    transfer_id: &str,
    local: &str,
    remote: &str,
    cancel: &std::sync::atomic::AtomicBool,
    started: Instant,
) -> Result<(), String> {
    let total = tokio::fs::metadata(local).await.map(|m| m.len()).unwrap_or(0);
    let mut src = tokio::fs::File::open(local)
        .await
        .map_err(|e| format!("open local failed: {e}"))?;
    let sftp = open_sftp(state, session_id).await?;
    let mut dst = sftp
        .open_with_flags(remote, OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE)
        .await
        .map_err(|e| format!("open remote failed: {e}"))?;
    emit_progress(app, transfer_id, "running", 0, total, started);
    let mut buf = vec![0u8; CHUNK];
    let mut done = 0u64;
    let mut last_emit = Instant::now();
    let result = loop {
        if cancel.load(Ordering::Relaxed) {
            break Err("cancelled".to_string());
        }
        match src.read(&mut buf).await {
            Ok(0) => break Ok(()),
            Ok(n) => {
                if let Err(e) = dst.write_all(&buf[..n]).await {
                    break Err(format!("write failed: {e}"));
                }
                done += n as u64;
                if last_emit.elapsed().as_millis() >= PROGRESS_EVERY_MS {
                    emit_progress(app, transfer_id, "running", done, total, started);
                    last_emit = Instant::now();
                }
            }
            Err(e) => break Err(format!("read failed: {e}")),
        }
    };
    let _ = dst.shutdown().await;
    let _ = sftp.close().await;
    if result.is_ok() {
        emit_progress(app, transfer_id, "done", done, total, started);
    }
    result
}
