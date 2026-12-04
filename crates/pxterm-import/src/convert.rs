//! Export of imported data: JSON (default, agent-first) and `~/.ssh/config`
//! text for SSH sessions.

use crate::session::{Gateway, Session, SessionKind};
use serde::Serialize;
use std::path::Path;

fn default_sys_username() -> String {
    std::env::var("PXTERM_SYS_USERNAME")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("USERNAME").ok())
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_else(|| "unknown".to_string())
}

fn default_sys_hostname() -> String {
    std::env::var("PXTERM_SYS_HOSTNAME")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .or_else(|| {
            std::fs::read_to_string("/etc/hostname")
                .ok()
                .map(|s| s.trim().to_string())
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Import a MobaXterm `.ini` / `.mxtsessions` / `.moba` file into the
/// structured [`ImportResult`] (sessions, folders, decrypted credentials).
///
/// `master_password` selects the AES-256-CFB8 scheme; without it the
/// nibble-cipher scheme is used, seeded with `sys_username`/`sys_hostname`
/// (defaulting to the current machine's values). Sessions that fail to parse
/// are skipped; per-credential decryption failures are reported in
/// [`Credential::error`].
pub fn import_mobaxterm(
    path: &Path,
    master_password: Option<&str>,
    sys_username: Option<String>,
    sys_hostname: Option<String>,
) -> anyhow::Result<ImportResult> {
    use crate::crypto::{Scheme, decrypt_credential, decrypt_password, split_password_key};
    use crate::ini::IniFile;
    use crate::session::parse_session_line;

    let ini = IniFile::load(path)?;
    let bookmark_folders = ini.bookmark_folders();
    let mut sessions: Vec<Session> = Vec::new();
    for bf in &bookmark_folders {
        for (name, line) in &bf.lines {
            if let Ok(s) = parse_session_line(name, &bf.name, line) {
                sessions.push(s);
            }
        }
    }

    let session_p = ini.get("Misc", "SessionP").unwrap_or("").to_string();
    let sys_user_owned;
    let sys_host_owned;
    let scheme = match master_password {
        Some(m) => Scheme::Master(m),
        None => {
            sys_user_owned = sys_username.unwrap_or_else(default_sys_username);
            sys_host_owned = sys_hostname.unwrap_or_else(default_sys_hostname);
            Scheme::Nibble {
                sys_user: &sys_user_owned,
                sys_host: &sys_host_owned,
            }
        }
    };

    let mut credentials: Vec<Credential> = Vec::new();
    if let Some(sec) = ini.section("Passwords") {
        for (id, value) in &sec.entries {
            let (user, host) = split_password_key(id);
            let (password, error) = match decrypt_password(&scheme, &user, &host, value) {
                Ok(p) => (Some(p), None),
                Err(e) => (None, Some(e.to_string())),
            };
            credentials.push(Credential {
                id: id.clone(),
                kind: "password".into(),
                user: Some(user),
                host: Some(host),
                password,
                error,
            });
        }
    }
    if let Some(sec) = ini.section("Credentials") {
        for (id, value) in &sec.entries {
            let mut parts = value.splitn(2, ':');
            let user = parts.next().unwrap_or("");
            let encrypted = parts.next().unwrap_or("");
            if encrypted.is_empty() {
                continue;
            }
            let (password, error) = match decrypt_credential(&scheme, &session_p, encrypted) {
                Ok(p) => (Some(p), None),
                Err(e) => (None, Some(e.to_string())),
            };
            credentials.push(Credential {
                id: id.clone(),
                kind: "credential".into(),
                user: Some(user.to_string()),
                host: None,
                password,
                error,
            });
        }
    }

    Ok(ImportResult {
        folders: bookmark_folders
            .iter()
            .map(|bf| Folder {
                name: bf.display_path(),
                icon: bf.icon,
            })
            .collect(),
        credentials,
        sessions,
    })
}

/// One bookmark folder of the import.
#[derive(Debug, Clone, Serialize)]
pub struct Folder {
    /// Display path (`SubRep`); root folder is "User sessions".
    pub name: String,
    pub icon: i64,
}

/// A decrypted `[Passwords]` or `[Credentials]` entry.
#[derive(Debug, Clone, Serialize)]
pub struct Credential {
    /// Original INI key, e.g. `ssh22:user@host` or a credential name.
    pub id: String,
    /// `password` (per-connection) or `credential` (global username/password pair).
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// Decrypted password; None when decryption failed (see `error`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Root JSON document of an import.
#[derive(Debug, Serialize)]
pub struct ImportResult {
    pub sessions: Vec<Session>,
    pub folders: Vec<Folder>,
    pub credentials: Vec<Credential>,
}

fn sanitize_host_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() {
        "unnamed".to_string()
    } else {
        s
    }
}

fn jump_host(g: &Gateway) -> String {
    let user = g.user.as_deref().unwrap_or("");
    let at = if user.is_empty() { "" } else { "@" };
    let port = g.port.map(|p| format!(":{p}")).unwrap_or_default();
    format!("{user}{at}{}{port}", g.host)
}

/// Render SSH sessions as an OpenSSH `config` file fragment.
pub fn to_ssh_config(sessions: &[Session]) -> String {
    let mut out = String::new();
    out.push_str("# Generated by pxterm-import from MobaXterm sessions\n");
    for s in sessions {
        let SessionKind::Ssh(ssh) = &s.kind else {
            continue;
        };
        out.push_str(&format!("Host {}\n", sanitize_host_name(&s.name)));
        out.push_str(&format!("    HostName {}\n", ssh.host));
        if let Some(port) = ssh.port {
            out.push_str(&format!("    Port {port}\n"));
        }
        if let Some(user) = &ssh.user {
            out.push_str(&format!("    User {user}\n"));
        }
        if let Some(key) = &ssh.private_key {
            out.push_str(&format!("    IdentityFile {key}\n"));
        }
        if !ssh.gateways.is_empty() {
            let jump = ssh
                .gateways
                .iter()
                .map(jump_host)
                .collect::<Vec<_>>()
                .join(",");
            out.push_str(&format!("    ProxyJump {jump}\n"));
        }
        if ssh.compression {
            out.push_str("    Compression yes\n");
        }
        if !ssh.x11_forwarding {
            // OpenSSH default is no X11; emit nothing when disabled.
        } else {
            out.push_str("    ForwardX11 yes\n");
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{ProxySettings, ProxyType, SshSession, SessionType, TerminalSettings};

    fn ssh_session(name: &str) -> Session {
        Session {
            name: name.into(),
            folder: String::new(),
            session_type: SessionType::Ssh,
            icon: 109,
            display_reconnect_message: true,
            start_mode: 0,
            comment: None,
            tab_color: -1,
            terminal: TerminalSettings::default(),
            kind: SessionKind::Ssh(SshSession {
                host: "192.0.2.10".into(),
                port: Some(22),
                user: Some("testuser".into()),
                x11_forwarding: false,
                compression: true,
                exec_command: None,
                do_not_exit_after_command: false,
                remote_env: 0,
                private_key: Some("C:\\keys\\id_rsa".into()),
                sftp_browser: true,
                follow_ssh_path: true,
                proxy: ProxySettings {
                    kind: ProxyType::None,
                    host: None,
                    port: None,
                    login: None,
                    command: None,
                },
                adapt_locales: false,
                ssh_version: 0,
                kex_algorithms: None,
                host_key_types: None,
                ciphers: None,
                disconnect_on_trivial_auth: false,
                prefer_known_hostkey: true,
                agent_auth: true,
                agent_forwarding: false,
                certificate: None,
                host_certificate: None,
                chokes_full_kexinit: false,
                gateways: vec![
                    Gateway {
                        host: "gw1.example.com".into(),
                        port: Some(22),
                        user: Some("gwuser1".into()),
                        private_key: None,
                    },
                    Gateway {
                        host: "gw2.example.com".into(),
                        port: Some(2222),
                        user: Some("gwuser2".into()),
                        private_key: None,
                    },
                ],
            }),
        }
    }

    #[test]
    fn ssh_config_block() {
        let cfg = to_ssh_config(&[ssh_session("Test SSH (root)")]);
        assert!(cfg.contains("Host Test_SSH__root_"));
        assert!(cfg.contains("HostName 192.0.2.10"));
        assert!(cfg.contains("Port 22"));
        assert!(cfg.contains("User testuser"));
        assert!(cfg.contains("IdentityFile C:\\keys\\id_rsa"));
        assert!(cfg.contains("Compression yes"));
        assert!(cfg.contains(
            "ProxyJump gwuser1@gw1.example.com:22,gwuser2@gw2.example.com:2222"
        ));
    }
}
