//! `pxterm-import` CLI: import MobaXterm sessions into PXterm.

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use pxterm_import::convert::{Credential, Folder, ImportResult, to_ssh_config};
use pxterm_import::crypto::{Scheme, decrypt_credential, decrypt_password, split_password_key};
use pxterm_import::ini::IniFile;
use pxterm_import::session::{Session, parse_session_line};
use std::path::PathBuf;

/// PXterm session importers.
#[derive(Parser)]
#[command(name = "pxterm-import", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Import MobaXterm sessions from MobaXterm.ini / .mxtsessions / .moba.
    Mobaxterm {
        /// Path to MobaXterm.ini, .mxtsessions or .moba file.
        path: PathBuf,

        /// Master password (switches to the AES-256-CFB8 scheme).
        #[arg(long)]
        master_password: Option<String>,

        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,

        /// Write output to a file instead of stdout.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,

        /// Windows username on the machine where the file was written
        /// (seed of the no-master-password cipher). Defaults to the current one.
        #[arg(long)]
        sys_username: Option<String>,

        /// Windows computer name of the machine where the file was written
        /// (seed of the no-master-password cipher). Defaults to the current one.
        #[arg(long)]
        sys_hostname: Option<String>,
    },
}

#[derive(Copy, Clone, ValueEnum)]
enum OutputFormat {
    Json,
    Sshconfig,
}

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

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Mobaxterm {
            path,
            master_password,
            format,
            output,
            sys_username,
            sys_hostname,
        } => run_mobaxterm(path, master_password, format, output, sys_username, sys_hostname),
    }
}

fn run_mobaxterm(
    path: PathBuf,
    master_password: Option<String>,
    format: OutputFormat,
    output: Option<PathBuf>,
    sys_username: Option<String>,
    sys_hostname: Option<String>,
) -> Result<()> {
    let ini = IniFile::load(&path)
        .with_context(|| format!("cannot read {}", path.display()))?;

    // --- sessions -----------------------------------------------------------
    let bookmark_folders = ini.bookmark_folders();
    let mut sessions: Vec<Session> = Vec::new();
    let mut warnings = 0usize;
    for bf in &bookmark_folders {
        for (name, line) in &bf.lines {
            match parse_session_line(name, &bf.name, line) {
                Ok(s) => sessions.push(s),
                Err(e) => {
                    warnings += 1;
                    eprintln!("warning: skipping session '{name}': {e}");
                }
            }
        }
    }

    // --- credentials --------------------------------------------------------
    let session_p = ini.get("Misc", "SessionP").unwrap_or("").to_string();
    let scheme = match master_password.as_deref() {
        Some(m) => Scheme::Master(m),
        None => Scheme::Nibble {
            sys_user: &sys_username.unwrap_or_else(default_sys_username),
            sys_host: &sys_hostname.unwrap_or_else(default_sys_hostname),
        },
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
            // Value format: "username:encryptedpassword".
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

    // --- output --------------------------------------------------------------
    let n_sessions = sessions.len();
    let n_credentials = credentials.len();
    let rendered = match format {
        OutputFormat::Json => {
            let result = ImportResult {
                folders: bookmark_folders
                    .iter()
                    .map(|bf| Folder {
                        name: bf.display_path(),
                        icon: bf.icon,
                    })
                    .collect(),
                credentials,
                sessions,
            };
            serde_json::to_string_pretty(&result)?
        }
        OutputFormat::Sshconfig => to_ssh_config(&sessions),
    };

    match output {
        Some(path) => {
            std::fs::write(&path, rendered)
                .with_context(|| format!("cannot write {}", path.display()))?;
            eprintln!("written to {}", path.display());
        }
        None => println!("{rendered}"),
    }

    eprintln!(
        "imported {n_sessions} session(s), {n_credentials} credential(s){}",
        if warnings > 0 {
            format!(", {warnings} warning(s)")
        } else {
            String::new()
        }
    );
    Ok(())
}
