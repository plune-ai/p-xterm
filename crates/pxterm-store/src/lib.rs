//! PXterm saved sessions: one versioned JSON file (`docs/session-format.md`).
//!
//! - Writes are atomic: a temporary file next to the target, flushed, then renamed over it.
//! - One writer at a time: an open `Store` holds an exclusive lock on `<file>.lock`;
//!   a second PXterm instance gets a clear error instead of overwriting the file.
//! - No secrets: passwords live in the OS store (`pxterm-secrets`), keyed by user, host, port.

pub mod mobaxterm;
pub mod mremoteng;
pub mod putty;
pub mod ssh_config;

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Ssh,
    Sftp,
    Telnet,
    Serial,
    Rdp,
    Vnc,
    Shell,
    Browser,
    /// Imported, but PXterm cannot open it yet; the original fields are in `options`.
    Other,
}

/// Protocol name from another app (PuTTY `ssh`, mRemoteNG `SSH2`, a CSV `RDP` …) → kind.
/// Anything PXterm has no kind for is `Other`; the importer keeps the original value.
pub(crate) fn kind_from_protocol(protocol: &str) -> Kind {
    match protocol.trim().to_ascii_lowercase().as_str() {
        "" | "ssh" | "ssh1" | "ssh2" => Kind::Ssh,
        "sftp" => Kind::Sftp,
        "telnet" => Kind::Telnet,
        "serial" => Kind::Serial,
        "rdp" => Kind::Rdp,
        "vnc" => Kind::Vnc,
        "http" | "https" => Kind::Browser,
        _ => Kind::Other,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub name: String,
    /// Folder path, segments separated by `/`; empty = root.
    #[serde(default)]
    pub folder: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// Path of a private key file (never the key itself).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_path: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default)]
    pub pinned: bool,
    /// Protocol settings, and `mobaxterm` with the original import record.
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub options: serde_json::Map<String, serde_json::Value>,
    pub created: u64,
    pub modified: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used: Option<u64>,
}

impl Session {
    pub fn new(name: impl Into<String>, kind: Kind) -> Self {
        let now = now();
        Self {
            id: new_id(),
            name: name.into(),
            folder: String::new(),
            kind,
            host: None,
            port: None,
            user: None,
            key_path: None,
            tags: vec![],
            pinned: false,
            options: Default::default(),
            created: now,
            modified: now,
            last_used: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct FileFormat {
    version: u32,
    sessions: Vec<Session>,
}

pub struct Store {
    path: PathBuf,
    sessions: Vec<Session>,
    _lock: File,
}

impl Store {
    /// Open (or start) the store at `path`, taking the single-writer lock.
    pub fn open(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(lock_path(&path))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "the sessions file is open in another PXterm window",
                ));
            }
            Err(TryLockError::Error(e)) => return Err(e),
        }
        let sessions = match std::fs::read_to_string(&path) {
            Ok(text) => parse(&text)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(e),
        };
        Ok(Self { path, sessions, _lock: lock })
    }

    pub fn sessions(&self) -> &[Session] {
        &self.sessions
    }

    pub fn get(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }

    /// Insert or replace by id; stamps `modified`. Saved at once.
    pub fn upsert(&mut self, mut session: Session) -> io::Result<()> {
        session.modified = now();
        match self.sessions.iter_mut().find(|s| s.id == session.id) {
            Some(slot) => *slot = session,
            None => self.sessions.push(session),
        }
        self.save()
    }

    /// Remove and return it, so the caller can offer undo (upsert it back).
    pub fn delete(&mut self, id: &str) -> io::Result<Option<Session>> {
        let Some(i) = self.sessions.iter().position(|s| s.id == id) else {
            return Ok(None);
        };
        let removed = self.sessions.remove(i);
        self.save()?;
        Ok(Some(removed))
    }

    pub fn duplicate(&mut self, id: &str) -> io::Result<Option<Session>> {
        let Some(src) = self.get(id).cloned() else { return Ok(None) };
        let now = now();
        let copy = Session {
            id: new_id(),
            name: format!("{} (copy)", src.name),
            created: now,
            modified: now,
            last_used: None,
            pinned: false,
            ..src
        };
        self.sessions.push(copy.clone());
        self.save()?;
        Ok(Some(copy))
    }

    /// Record a connection: feeds the «Recent» list.
    pub fn touch(&mut self, id: &str) -> io::Result<()> {
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) {
            s.last_used = Some(now());
            self.save()?;
        }
        Ok(())
    }

    /// Add imported sessions, skipping any whose folder and name already exist,
    /// so importing the same file twice adds nothing. Returns (added, skipped).
    pub fn add_imported(&mut self, sessions: Vec<Session>) -> io::Result<(usize, usize)> {
        let (mut added, mut skipped) = (0, 0);
        for s in sessions {
            if self.sessions.iter().any(|e| e.folder == s.folder && e.name == s.name) {
                skipped += 1;
            } else {
                self.sessions.push(s);
                added += 1;
            }
        }
        self.save()?;
        Ok((added, skipped))
    }

    fn save(&self) -> io::Result<()> {
        let text = serde_json::to_string_pretty(&FileFormat {
            version: FORMAT_VERSION,
            sessions: self.sessions.clone(),
        })
        .map_err(io::Error::other)?;
        let tmp = self.path.with_extension("json.tmp");
        {
            let mut f = File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
        }
        // Replaces the old file in one step on Windows, macOS and Linux.
        std::fs::rename(&tmp, &self.path)
    }
}

fn parse(text: &str) -> io::Result<Vec<Session>> {
    #[derive(Deserialize)]
    struct Head {
        version: u32,
    }
    let head: Head = serde_json::from_str(text)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("sessions file is damaged: {e}")))?;
    if head.version > FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "sessions file is format v{}, written by a newer PXterm; this one reads up to v{FORMAT_VERSION}",
                head.version
            ),
        ));
    }
    let file: FileFormat = serde_json::from_str(text)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("sessions file is damaged: {e}")))?;
    Ok(file.sessions)
}

fn lock_path(path: &Path) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(".lock");
    PathBuf::from(p)
}

pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Unique enough for one user's session file: time in ns + a process counter.
// ponytail: not a UUID; switch to the uuid crate if ids ever travel between machines (Team sync).
pub(crate) fn new_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let ns = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{ns:x}-{:x}", N.fetch_add(1, Ordering::Relaxed))
}
