//! SFTP operations via russh-sftp, reusing the SSH connection of a live
//! terminal session (a second channel with the "sftp" subsystem).

use std::time::UNIX_EPOCH;

use russh_sftp::client::SftpSession;
use serde::Serialize;
use tauri::State;
use tokio::io;

use crate::AppState;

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

#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_download(
    state: State<'_, AppState>,
    session_id: String,
    remote: String,
    local: String,
) -> Result<(), String> {
    let sftp = open_sftp(&state, &session_id).await?;
    let mut src = sftp
        .open(&remote)
        .await
        .map_err(|e| format!("open remote failed: {e}"))?;
    let mut dst = tokio::fs::File::create(&local)
        .await
        .map_err(|e| format!("open local failed: {e}"))?;
    io::copy(&mut src, &mut dst)
        .await
        .map_err(|e| format!("copy failed: {e}"))?;
    let _ = sftp.close().await;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn sftp_upload(
    state: State<'_, AppState>,
    session_id: String,
    local: String,
    remote: String,
) -> Result<(), String> {
    let sftp = open_sftp(&state, &session_id).await?;
    let mut src = tokio::fs::File::open(&local)
        .await
        .map_err(|e| format!("open local failed: {e}"))?;
    let mut dst = sftp
        .create(&remote)
        .await
        .map_err(|e| format!("open remote failed: {e}"))?;
    io::copy(&mut src, &mut dst)
        .await
        .map_err(|e| format!("copy failed: {e}"))?;
    let _ = sftp.close().await;
    Ok(())
}
