//! Session model and parser for MobaXterm session lines.
//!
//! A session line looks like:
//! `#<reconnect>#<icon>#<group1>#<group2>#<start_mode>#<comment>#<tab_color>`
//! where `group1` (connection settings) and `group2` (terminal settings) are
//! `%`-separated lists. The connection-settings layout depends on the session
//! type (index 0 of group1): SSH=0, RDP=4, VNC=5, SFTP=7, Browser=11.
//!
//! Escapes used inside values: `__PTVIRG__`=`;`, `__DBLQUO__`=`"`,
//! `__PIPE__`=`|`, `__PERCENT__`=`%`, `__DIEZE__`=`#`, `_CurrentDrive_`=`C:\`.
//! Booleans: `-1` = enabled, `0` = disabled.

use serde::Serialize;
use std::fmt;

// ---------------------------------------------------------------------------
// Escapes
// ---------------------------------------------------------------------------

/// Decode MobaXterm escape tokens in a value.
pub fn unescape(value: &str) -> String {
    value
        .replace("__PTVIRG__", ";")
        .replace("__DBLQUO__", "\"")
        .replace("__PIPE__", "|")
        .replace("__PERCENT__", "%")
        .replace("__DIEZE__", "#")
        // `_CurrentDrive_` stands for `C:\`. Real files write it both as
        // `_CurrentDrive_\path` (backslash already present) and
        // `_CurrentDrive_path`; handle the backslashed form first so we never
        // produce `C:\\path`.
        .replace("_CurrentDrive_\\", "C:\\")
        .replace("_CurrentDrive_", "C:\\")
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn parse_bool(v: Option<&str>) -> bool {
    v == Some("-1")
}

fn parse_u16(v: Option<&str>) -> Option<u16> {
    v.filter(|s| !s.is_empty()).and_then(|s| s.parse().ok())
}

fn parse_i64(v: Option<&str>, default: i64) -> i64 {
    v.filter(|s| !s.is_empty())
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

fn opt_string(v: Option<&str>) -> Option<String> {
    v.filter(|s| !s.is_empty()).map(unescape)
}

/// Username where `<default>` (MobaXterm's "use in-app default") maps to None.
fn user_string(v: Option<&str>) -> Option<String> {
    v.filter(|s| !s.is_empty() && *s != "<default>").map(unescape)
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionType {
    Ssh,
    Rdp,
    Vnc,
    Sftp,
    Browser,
    Unknown,
}

impl SessionType {
    pub fn from_id(id: i64) -> Self {
        match id {
            0 => Self::Ssh,
            4 => Self::Rdp,
            5 => Self::Vnc,
            7 => Self::Sftp,
            11 => Self::Browser,
            _ => Self::Unknown,
        }
    }

    /// Default icon number per session type (SSH=109, RDP=91, VNC=128,
    /// SFTP=140, Browser=313).
    pub fn default_icon(&self) -> i64 {
        match self {
            Self::Ssh => 109,
            Self::Rdp => 91,
            Self::Vnc => 128,
            Self::Sftp => 140,
            Self::Browser => 313,
            Self::Unknown => 0,
        }
    }
}

impl fmt::Display for SessionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Ssh => "ssh",
            Self::Rdp => "rdp",
            Self::Vnc => "vnc",
            Self::Sftp => "sftp",
            Self::Browser => "browser",
            Self::Unknown => "unknown",
        };
        f.write_str(s)
    }
}

/// One hop of an SSH gateway chain (`__PIPE__`-separated lists in the file).
#[derive(Debug, Clone, Serialize)]
pub struct Gateway {
    pub host: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private_key: Option<String>,
}

/// SSH proxy types (group1 index 19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProxyType {
    None,
    Socks4,
    Socks5,
    Http,
    Telnet,
    Local,
    SshForwarding,
    SshCommand,
    Unknown,
}

impl ProxyType {
    pub fn from_id(id: i64) -> Self {
        match id {
            0 => Self::None,
            1 => Self::Socks4,
            2 => Self::Socks5,
            3 => Self::Http,
            4 => Self::Telnet,
            5 => Self::Local,
            6 => Self::SshForwarding,
            7 => Self::SshCommand,
            _ => Self::Unknown,
        }
    }
}

/// SFTP proxy types (SFTP group1 index 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SftpProxyType {
    None,
    Socks4,
    Socks4Auth,
    Socks5,
    Socks5Auth,
    Web,
    WebBasicAuth,
    WebDigestAuth,
    WebNtlmAuth,
    Unknown,
}

impl SftpProxyType {
    pub fn from_id(id: i64) -> Self {
        match id {
            0 => Self::None,
            1 => Self::Socks4,
            2 => Self::Socks4Auth,
            3 => Self::Socks5,
            4 => Self::Socks5Auth,
            5 => Self::Web,
            6 => Self::WebBasicAuth,
            7 => Self::WebDigestAuth,
            8 => Self::WebNtlmAuth,
            _ => Self::Unknown,
        }
    }
}

/// SSH-style proxy settings.
#[derive(Debug, Clone, Serialize)]
pub struct ProxySettings {
    #[serde(rename = "type")]
    pub kind: ProxyType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

/// SFTP-style proxy settings. Note: MobaXterm stores the SFTP proxy password
/// in plaintext in the file (known format weakness).
#[derive(Debug, Clone, Serialize)]
pub struct SftpProxySettings {
    #[serde(rename = "type")]
    pub kind: SftpProxyType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    /// Plaintext in the source file — do not log or display carelessly.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

// ---------------------------------------------------------------------------
// Per-protocol session payloads
// ---------------------------------------------------------------------------

/// SSH session (type id 0). Indices per the v26.3 format description.
#[derive(Debug, Clone, Serialize)]
pub struct SshSession {
    pub host: String,
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    pub x11_forwarding: bool,
    pub compression: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exec_command: Option<String>,
    pub do_not_exit_after_command: bool,
    pub remote_env: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private_key: Option<String>,
    pub sftp_browser: bool,
    pub follow_ssh_path: bool,
    pub proxy: ProxySettings,
    pub adapt_locales: bool,
    pub ssh_version: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kex_algorithms: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_key_types: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ciphers: Option<String>,
    pub disconnect_on_trivial_auth: bool,
    pub prefer_known_hostkey: bool,
    pub agent_auth: bool,
    pub agent_forwarding: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certificate: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_certificate: Option<String>,
    pub chokes_full_kexinit: bool,
    pub gateways: Vec<Gateway>,
}

/// RDP session (type id 4).
#[derive(Debug, Clone, Serialize)]
pub struct RdpSession {
    pub host: String,
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    pub admin_console: bool,
    pub redirect_ports: bool,
    pub redirect_drives: bool,
    pub redirect_printers: bool,
    pub enhanced_graphics: bool,
    /// Resolution enum: 0 = fit to terminal, 1 = fit to screen, 2..26 = fixed sizes.
    pub resolution: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_command: Option<String>,
    pub gateways: Vec<Gateway>,
    /// Audio: 0 = none, 1 = redirect, 2 = play on remote server.
    pub audio: i64,
    pub native_auth: bool,
    pub redirect_clipboard: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rdp_gateway: Option<String>,
    pub forward_keyboard_shortcuts: bool,
    pub settings_bar: bool,
    pub credssp: bool,
    pub redirect_microphone: bool,
    pub autoscale: bool,
    /// Zoom enum: 0 = no, 1 = auto, 2..12 = 25%..360%.
    pub zoom: i64,
    /// Color depth: 0 = auto, 1 = 8bit, 2 = 16bit, 3 = 24bit, 4 = 32bit.
    pub color_depth: i64,
    pub redirect_smartcards: bool,
    /// Server authentication: 0 = none, 1 = force, 2 = prompt.
    pub server_auth: i64,
    /// Raw expert-settings string (comma-separated sub-structure), if set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expert_settings: Option<String>,
}

/// VNC session (type id 5).
#[derive(Debug, Clone, Serialize)]
pub struct VncSession {
    pub host: String,
    pub port: Option<u16>,
    pub autoscale: bool,
    pub view_only: bool,
    pub gateways: Vec<Gateway>,
    pub settings_bar: bool,
    pub new_engine: bool,
    pub ssl_tunneling: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unix_login: Option<String>,
    pub proxy: ProxySettings,
}

/// SFTP session (type id 7).
#[derive(Debug, Clone, Serialize)]
pub struct SftpSession {
    pub host: String,
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    pub utf8_charset: bool,
    pub compression: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_dir: Option<String>,
    pub ascii_mode: bool,
    pub two_step_auth: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private_key: Option<String>,
    pub proxy: SftpProxySettings,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_dir: Option<String>,
    pub preserve_dates: bool,
}

/// Browser session (type id 11).
#[derive(Debug, Clone, Serialize)]
pub struct BrowserSession {
    /// The URL is stored in the "host" field of the line.
    pub url: String,
    pub display_top_bar: bool,
    pub display_back_button: bool,
    pub display_forward_button: bool,
    pub display_refresh_button: bool,
    pub display_stop_button: bool,
    pub display_home_button: bool,
    pub display_address_bar: bool,
    pub external_popup_windows: bool,
    /// IE emulation: 0 = none, 1..5 = IE7..IE11.
    pub ie_emulation: i64,
    /// Engine: 0 = IE, 1 = Chrome, 2 = Firefox, 3 = Edge.
    pub engine: i64,
    pub edge_display_top_bar: bool,
    pub edge_context_menus: bool,
    pub edge_external_popups: bool,
    pub edge_smartscreen: bool,
    pub edge_insecure_localhost: bool,
    pub edge_stored_passwords: bool,
    /// Edge proxy: 0 = system, 1 = none, 2 = autodetect, 3 = server, 4 = script.
    pub edge_proxy: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_proxy_server: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_proxy_port: Option<u16>,
}

// ---------------------------------------------------------------------------
// Terminal settings (group2)
// ---------------------------------------------------------------------------

/// Terminal / display settings (the second `%`-separated group).
///
/// Note: when the color scheme (index 16) is a custom 16-color list instead of
/// a `_Std_Colors_N_`-style token, all subsequent indices shift; that layout is
/// not yet decoded (expert settings stay in the raw string).
#[derive(Debug, Clone, Serialize)]
pub struct TerminalSettings {
    pub font: String,
    pub font_size: i64,
    /// Charset enum: 0 = ISO-8859-1, 13 = ISO-8859-15, 15 = UTF-8, 22 = CP850.
    pub charset: i64,
    pub foreground: String,
    pub background: String,
    pub cursor_color: String,
    /// Cursor type: 0 block, 1 underline, 2 line, 3..5 blinking variants.
    pub cursor_type: i64,
    pub backspace_sends_bs: bool,
    pub log_output: bool,
    pub terminal_type: String,
    pub lock_terminal_title: bool,
    pub color_scheme: String,
    pub rows: i64,
    pub columns: i64,
    /// Syntax highlighting: 0 none, 1 standard, 2 shell, 3 Cisco, 4 Perl, 5 SQL.
    pub syntax_highlighting: i64,
    /// Raw expert-settings string (comma-separated sub-structure), if set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expert_settings: Option<String>,
}

impl Default for TerminalSettings {
    fn default() -> Self {
        Self {
            font: "MobaFont".into(),
            font_size: 10,
            charset: 15,
            foreground: "236,236,236".into(),
            background: "30,30,30".into(),
            cursor_color: "180,180,192".into(),
            cursor_type: 0,
            backspace_sends_bs: true,
            log_output: false,
            terminal_type: "xterm".into(),
            lock_terminal_title: true,
            color_scheme: "_Std_Colors_0_".into(),
            rows: 80,
            columns: 24,
            syntax_highlighting: 1,
            expert_settings: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Session
// ---------------------------------------------------------------------------

/// Per-protocol payload, serialized inline with a `protocol` tag.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "protocol", rename_all = "lowercase")]
pub enum SessionKind {
    Ssh(SshSession),
    Rdp(RdpSession),
    Vnc(VncSession),
    Sftp(SftpSession),
    Browser(BrowserSession),
    /// Unrecognized session type: raw group1 fields are kept.
    Other { fields: Vec<String> },
}

/// A fully parsed session.
#[derive(Debug, Clone, Serialize)]
pub struct Session {
    pub name: String,
    /// Folder path from the bookmark section (`SubRep`); empty = root.
    pub folder: String,
    #[serde(rename = "type")]
    pub session_type: SessionType,
    pub icon: i64,
    pub display_reconnect_message: bool,
    /// Start mode: 0 tab, 1 detached, 2 maximized detached, 3 fullscreen.
    pub start_mode: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Custom tab color as decimal RGB; -1 = not set.
    pub tab_color: i64,
    pub terminal: TerminalSettings,
    #[serde(flatten)]
    pub kind: SessionKind,
}

/// Parse error for a session line.
#[derive(Debug)]
pub struct SessionParseError(pub String);

impl fmt::Display for SessionParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "session parse error: {}", self.0)
    }
}

impl std::error::Error for SessionParseError {}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

fn parse_gateways(hosts_raw: &str, ports_raw: &str, users_raw: &str, keys_raw: &str) -> Vec<Gateway> {
    if hosts_raw.is_empty() {
        return Vec::new();
    }
    let hosts: Vec<&str> = hosts_raw.split("__PIPE__").collect();
    let ports: Vec<&str> = ports_raw.split("__PIPE__").collect();
    let users: Vec<&str> = users_raw.split("__PIPE__").collect();
    let keys: Vec<&str> = keys_raw.split("__PIPE__").collect();
    hosts
        .iter()
        .enumerate()
        .map(|(i, h)| Gateway {
            host: unescape(h),
            port: parse_u16(ports.get(i).copied()),
            user: users.get(i).filter(|s| !s.is_empty()).map(|s| unescape(s)),
            private_key: keys.get(i).filter(|s| !s.is_empty()).map(|s| unescape(s)),
        })
        .collect()
}

fn parse_proxy(f: &[&str]) -> ProxySettings {
    let g = |i: usize| f.get(i).copied();
    ProxySettings {
        kind: ProxyType::from_id(parse_i64(g(19), 0)),
        host: opt_string(g(20)),
        port: parse_u16(g(21)),
        login: opt_string(g(22)),
        command: opt_string(g(26)),
    }
}

fn parse_terminal(g2: &[&str]) -> TerminalSettings {
    let g = |i: usize| g2.get(i).copied();
    let mut t = TerminalSettings::default();
    if let Some(font) = g(0).filter(|s| !s.is_empty()) {
        t.font = unescape(font);
    }
    t.font_size = parse_i64(g(1), 10);
    t.charset = parse_i64(g(5), 15);
    if let Some(fg) = g(6).filter(|s| !s.is_empty()) {
        t.foreground = fg.to_string();
    }
    if let Some(bg) = g(7).filter(|s| !s.is_empty()) {
        t.background = bg.to_string();
    }
    if let Some(cc) = g(8).filter(|s| !s.is_empty()) {
        t.cursor_color = cc.to_string();
    }
    t.cursor_type = parse_i64(g(9), 0);
    t.backspace_sends_bs = parse_bool(g(10));
    t.log_output = parse_bool(g(11));
    if let Some(tt) = g(13).filter(|s| !s.is_empty()) {
        t.terminal_type = tt.to_string();
    }
    t.lock_terminal_title = parse_bool(g(14));
    if let Some(cs) = g(16).filter(|s| !s.is_empty()) {
        t.color_scheme = cs.to_string();
    }
    t.rows = parse_i64(g(17), 80);
    t.columns = parse_i64(g(18), 24);
    t.syntax_highlighting = parse_i64(g(20), 1);
    t.expert_settings = g(28).filter(|s| !s.is_empty()).map(|s| s.to_string());
    t
}

/// Parse a raw session line (the part after `Name=`).
///
/// `folder` is the bookmark `SubRep` the session belongs to.
pub fn parse_session_line(
    name: &str,
    folder: &str,
    line: &str,
) -> Result<Session, SessionParseError> {
    let chunks: Vec<&str> = line.split('#').collect();
    if chunks.len() < 4 {
        return Err(SessionParseError(format!(
            "line for session '{name}' has {} '#' chunks, expected at least 4",
            chunks.len()
        )));
    }
    let reconnect = chunks[0];
    let display_reconnect_message = !reconnect.contains("logout");
    let icon = chunks[1].trim().parse::<i64>().unwrap_or(0);
    let g1: Vec<&str> = chunks[2].split('%').collect();
    let g2: Vec<&str> = chunks[3].split('%').collect();
    let start_mode = chunks
        .get(4)
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(0);
    let comment_raw = chunks.get(5).copied().unwrap_or("");
    // MobaXterm writes a single space as the "empty comment" placeholder.
    let comment = if comment_raw.is_empty() || comment_raw == " " {
        None
    } else {
        Some(unescape(comment_raw))
    };
    let tab_color = chunks
        .get(6)
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(-1);

    let terminal = parse_terminal(&g2);
    let f = |i: usize| g1.get(i).copied();
    let type_id = parse_i64(f(0), -1);
    let session_type = SessionType::from_id(type_id);

    let kind = match session_type {
        SessionType::Ssh => SessionKind::Ssh(SshSession {
            host: f(1).map(unescape).unwrap_or_default(),
            port: parse_u16(f(2)).or(Some(22)),
            user: user_string(f(3)),
            x11_forwarding: parse_bool(f(5)),
            compression: parse_bool(f(6)),
            exec_command: opt_string(f(7)),
            do_not_exit_after_command: parse_bool(f(11)),
            remote_env: parse_i64(f(13), 0),
            private_key: opt_string(f(14)),
            sftp_browser: parse_bool(f(16)),
            follow_ssh_path: parse_bool(f(17)),
            proxy: parse_proxy(&g1),
            adapt_locales: parse_bool(f(23)),
            ssh_version: parse_i64(f(27), 0),
            kex_algorithms: opt_string(f(28)),
            host_key_types: opt_string(f(29)),
            ciphers: opt_string(f(30)),
            disconnect_on_trivial_auth: parse_bool(f(31)),
            prefer_known_hostkey: parse_bool(f(32)),
            agent_auth: parse_bool(f(33)),
            agent_forwarding: parse_bool(f(34)),
            certificate: opt_string(f(35)),
            host_certificate: opt_string(f(36)),
            chokes_full_kexinit: parse_bool(f(37)),
            gateways: parse_gateways(
                f(8).unwrap_or(""),
                f(9).unwrap_or(""),
                f(10).unwrap_or(""),
                f(15).unwrap_or(""),
            ),
        }),
        SessionType::Rdp => SessionKind::Rdp(RdpSession {
            host: f(1).map(unescape).unwrap_or_default(),
            port: parse_u16(f(2)).or(Some(3389)),
            user: user_string(f(3)),
            admin_console: parse_bool(f(4)),
            redirect_ports: parse_bool(f(5)),
            redirect_drives: parse_bool(f(6)),
            redirect_printers: parse_bool(f(7)),
            enhanced_graphics: parse_bool(f(9)),
            resolution: parse_i64(f(10), 0),
            remote_command: opt_string(f(12)),
            gateways: parse_gateways(
                f(13).unwrap_or(""),
                f(14).unwrap_or(""),
                f(15).unwrap_or(""),
                f(18).unwrap_or(""),
            ),
            audio: parse_i64(f(16), 0),
            native_auth: parse_bool(f(17)),
            redirect_clipboard: parse_bool(f(19)),
            rdp_gateway: opt_string(f(20)),
            forward_keyboard_shortcuts: parse_bool(f(21)),
            settings_bar: parse_bool(f(22)),
            credssp: parse_bool(f(24)),
            redirect_microphone: parse_bool(f(25)),
            autoscale: parse_bool(f(26)),
            zoom: parse_i64(f(27), 0),
            color_depth: parse_i64(f(28), 0),
            redirect_smartcards: parse_bool(f(29)),
            server_auth: parse_i64(f(30), 0),
            expert_settings: opt_string(f(31)),
        }),
        SessionType::Vnc => SessionKind::Vnc(VncSession {
            host: f(1).map(unescape).unwrap_or_default(),
            port: parse_u16(f(2)).or(Some(5900)),
            autoscale: parse_bool(f(3)),
            view_only: parse_bool(f(4)),
            gateways: parse_gateways(
                f(5).unwrap_or(""),
                f(6).unwrap_or(""),
                f(7).unwrap_or(""),
                f(8).unwrap_or(""),
            ),
            settings_bar: parse_bool(f(9)),
            new_engine: parse_bool(f(10)),
            ssl_tunneling: parse_bool(f(11)),
            unix_login: opt_string(f(12)),
            proxy: ProxySettings {
                kind: ProxyType::from_id(parse_i64(f(13), 0)),
                host: opt_string(f(14)),
                port: parse_u16(f(15)),
                login: opt_string(f(16)),
                command: None,
            },
        }),
        SessionType::Sftp => SessionKind::Sftp(SftpSession {
            host: f(1).map(unescape).unwrap_or_default(),
            port: parse_u16(f(2)).or(Some(22)),
            user: user_string(f(3)),
            utf8_charset: parse_bool(f(4)),
            compression: parse_bool(f(5)),
            remote_dir: opt_string(f(6)),
            ascii_mode: parse_bool(f(7)),
            two_step_auth: parse_bool(f(8)),
            private_key: opt_string(f(9)),
            proxy: SftpProxySettings {
                kind: SftpProxyType::from_id(parse_i64(f(10), 0)),
                host: opt_string(f(11)),
                port: parse_u16(f(12)),
                login: opt_string(f(13)),
                password: opt_string(f(14)),
            },
            local_dir: opt_string(f(15)),
            preserve_dates: parse_bool(f(16)),
        }),
        SessionType::Browser => SessionKind::Browser(BrowserSession {
            url: f(1).map(unescape).unwrap_or_default(),
            display_top_bar: parse_bool(f(2)),
            display_back_button: parse_bool(f(3)),
            display_forward_button: parse_bool(f(4)),
            display_refresh_button: parse_bool(f(5)),
            display_stop_button: parse_bool(f(6)),
            display_home_button: parse_bool(f(7)),
            display_address_bar: parse_bool(f(8)),
            external_popup_windows: parse_bool(f(9)),
            ie_emulation: parse_i64(f(10), 0),
            engine: parse_i64(f(11), 0),
            edge_display_top_bar: parse_bool(f(12)),
            edge_context_menus: parse_bool(f(13)),
            edge_external_popups: parse_bool(f(14)),
            edge_smartscreen: parse_bool(f(15)),
            edge_insecure_localhost: parse_bool(f(16)),
            edge_stored_passwords: parse_bool(f(17)),
            edge_proxy: parse_i64(f(18), 0),
            edge_proxy_server: opt_string(f(19)),
            edge_proxy_port: parse_u16(f(20)),
        }),
        SessionType::Unknown => SessionKind::Other {
            fields: g1.iter().map(|s| unescape(s)).collect(),
        },
    };

    Ok(Session {
        name: name.to_string(),
        folder: folder.to_string(),
        session_type,
        icon,
        display_reconnect_message,
        start_mode,
        comment,
        tab_color,
        terminal,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const G2: &str = "MobaFont%10%0%0%-1%15%236,236,236%30,30,30%180,180,192%0%-1%0%%xterm%-1%0%_Std_Colors_0_%80%24%0%1%-1%<none>%%0%0%-1%-1";

    fn ssh_line() -> String {
        let g1 = [
            "0",
            "192.0.2.10",
            "22",
            "testuser",
            "",
            "-1",
            "-1",
            "echo __PTVIRG__start__PTVIRG__ __DBLQUO__hi__DBLQUO__",
            "gw1.example.com__PIPE__gw2.example.com",
            "22__PIPE__2222",
            "gwuser1__PIPE__gwuser2",
            "0",
            "0",
            "0",
            "_CurrentDrive_\\keys\\id_rsa",
            "_CurrentDrive_\\keys\\gw1.key__PIPE__",
            "-1",
            "-1",
            "0",
            "3",
            "proxy.example.com",
            "8080",
            "proxyuser",
            "0",
            "0",
            "1",
            "",
            "0",
            "",
            "",
            "",
            "0",
            "-1",
            "-1",
            "0",
            "",
            "",
            "0",
            "",
        ]
        .join("%");
        format!(
            "#109#{g1}#{G2}#0#Comment with __DIEZE__tag and Euro €#-1"
        )
    }

    #[test]
    fn ssh_reference_line() {
        let s = parse_session_line("Reference SSH", "", &ssh_line()).unwrap();
        assert_eq!(s.session_type, SessionType::Ssh);
        assert_eq!(s.icon, 109);
        assert_eq!(s.start_mode, 0);
        assert_eq!(s.tab_color, -1);
        assert_eq!(s.comment.as_deref(), Some("Comment with #tag and Euro €"));
        assert!(s.display_reconnect_message);
        let SessionKind::Ssh(ssh) = &s.kind else {
            panic!("expected ssh kind");
        };
        assert_eq!(ssh.host, "192.0.2.10");
        assert_eq!(ssh.port, Some(22));
        assert_eq!(ssh.user.as_deref(), Some("testuser"));
        assert!(ssh.x11_forwarding);
        assert!(ssh.compression);
        assert_eq!(ssh.exec_command.as_deref(), Some("echo ;start; \"hi\""));
        assert_eq!(ssh.private_key.as_deref(), Some("C:\\keys\\id_rsa"));
        // Gateways zipped from __PIPE__ lists; second gateway has no key.
        assert_eq!(ssh.gateways.len(), 2);
        assert_eq!(ssh.gateways[0].host, "gw1.example.com");
        assert_eq!(ssh.gateways[0].port, Some(22));
        assert_eq!(ssh.gateways[0].user.as_deref(), Some("gwuser1"));
        assert_eq!(
            ssh.gateways[0].private_key.as_deref(),
            Some("C:\\keys\\gw1.key")
        );
        assert_eq!(ssh.gateways[1].host, "gw2.example.com");
        assert_eq!(ssh.gateways[1].port, Some(2222));
        assert_eq!(ssh.gateways[1].private_key, None);
        // HTTP proxy (id 3).
        assert_eq!(ssh.proxy.kind, ProxyType::Http);
        assert_eq!(ssh.proxy.host.as_deref(), Some("proxy.example.com"));
        assert_eq!(ssh.proxy.port, Some(8080));
        assert_eq!(ssh.proxy.login.as_deref(), Some("proxyuser"));
        // Terminal group.
        assert_eq!(s.terminal.font, "MobaFont");
        assert_eq!(s.terminal.charset, 15);
        assert_eq!(s.terminal.terminal_type, "xterm");
        assert_eq!(s.terminal.rows, 80);
        assert_eq!(s.terminal.columns, 24);
    }

    #[test]
    fn empty_comment_placeholder_is_none() {
        let line = format!("#109#0%192.0.2.99%22%root#{G2}#0# #-1");
        let s = parse_session_line("No Comment", "", &line).unwrap();
        assert_eq!(s.comment, None);
        assert_eq!(s.tab_color, -1);
        let SessionKind::Ssh(_ssh) = &s.kind else {
            panic!("expected ssh kind");
        };
        // "<default>" user maps to None.
        let line2 = format!("#109#0%192.0.2.99%22%<default>#{G2}#0# #-1");
        let s2 = parse_session_line("Default User", "", &line2).unwrap();
        let SessionKind::Ssh(ssh2) = &s2.kind else {
            panic!("expected ssh kind");
        };
        assert_eq!(ssh2.user, None);
    }

    fn rdp_line() -> String {
        let g1 = [
            "4",
            "192.0.2.20",
            "3389",
            "adminuser",
            "0",
            "0",
            "0",
            "0",
            "-1",
            "0",
            "0",
            "-1",
            "",
            "",
            "",
            "",
            "0",
            "0",
            "",
            "-1",
            "",
            "-1",
            "-1",
            "0",
            "-1",
            "0",
            "-1",
            "0",
            "0",
            "0",
            "0",
            "",
        ]
        .join("%");
        format!("#91#{g1}#{G2}#0# #-1")
    }

    #[test]
    fn rdp_reference_line() {
        let s = parse_session_line("Reference RDP", "Servers", &rdp_line()).unwrap();
        assert_eq!(s.session_type, SessionType::Rdp);
        assert_eq!(s.icon, 91);
        assert_eq!(s.folder, "Servers");
        let SessionKind::Rdp(rdp) = &s.kind else {
            panic!("expected rdp kind");
        };
        assert_eq!(rdp.host, "192.0.2.20");
        assert_eq!(rdp.port, Some(3389));
        assert_eq!(rdp.user.as_deref(), Some("adminuser"));
        assert!(!rdp.admin_console);
        assert!(rdp.redirect_clipboard);
        assert!(rdp.credssp);
        assert!(rdp.autoscale);
        assert_eq!(rdp.resolution, 0);
        assert!(rdp.gateways.is_empty());
    }

    fn vnc_line() -> String {
        let g1 = [
            "5",
            "192.0.2.30",
            "5900",
            "-1",
            "0",
            "",
            "",
            "",
            "",
            "-1",
            "0",
            "0",
            "",
            "0",
            "",
            "1080",
            "",
            "",
        ]
        .join("%");
        format!("#128#{g1}#{G2}#0# #-1")
    }

    #[test]
    fn vnc_reference_line() {
        let s = parse_session_line("Reference VNC", "Servers", &vnc_line()).unwrap();
        assert_eq!(s.session_type, SessionType::Vnc);
        assert_eq!(s.icon, 128);
        let SessionKind::Vnc(vnc) = &s.kind else {
            panic!("expected vnc kind");
        };
        assert_eq!(vnc.host, "192.0.2.30");
        assert_eq!(vnc.port, Some(5900));
        assert!(vnc.autoscale);
        assert!(!vnc.view_only);
        assert!(vnc.settings_bar);
        assert_eq!(vnc.proxy.kind, ProxyType::None);
        assert_eq!(vnc.proxy.port, Some(1080));
    }

    fn sftp_line() -> String {
        let g1 = [
            "7",
            "192.0.2.40",
            "22",
            "sftpuser",
            "-1",
            "0",
            "/upload",
            "0",
            "0",
            "_CurrentDrive_\\keys\\sftp.key",
            "0",
            "",
            "1080",
            "",
            "",
            "_CurrentDrive_\\localdir",
            "-1",
        ]
        .join("%");
        format!("#140#{g1}#{G2}#0# #-1")
    }

    #[test]
    fn sftp_reference_line() {
        let s = parse_session_line("Reference SFTP", "Servers", &sftp_line()).unwrap();
        assert_eq!(s.session_type, SessionType::Sftp);
        assert_eq!(s.icon, 140);
        let SessionKind::Sftp(sftp) = &s.kind else {
            panic!("expected sftp kind");
        };
        assert_eq!(sftp.host, "192.0.2.40");
        assert_eq!(sftp.port, Some(22));
        assert_eq!(sftp.user.as_deref(), Some("sftpuser"));
        assert!(sftp.utf8_charset);
        assert_eq!(sftp.remote_dir.as_deref(), Some("/upload"));
        assert_eq!(sftp.private_key.as_deref(), Some("C:\\keys\\sftp.key"));
        assert_eq!(sftp.local_dir.as_deref(), Some("C:\\localdir"));
        assert!(sftp.preserve_dates);
        assert_eq!(sftp.proxy.kind, SftpProxyType::None);
    }

    fn browser_line() -> String {
        let g1 = [
            "11",
            "https://192.0.2.50:8443",
            "-1",
            "-1",
            "-1",
            "-1",
            "-1",
            "-1",
            "-1",
            "0",
            "0",
            "3",
            "-1",
            "-1",
            "0",
            "-1",
            "0",
            "-1",
            "0",
            "",
            "",
        ]
        .join("%");
        format!("#313#{g1}#{G2}#0# #-1")
    }

    #[test]
    fn browser_reference_line() {
        let s = parse_session_line("Reference Browser", "Servers\\Web", &browser_line()).unwrap();
        assert_eq!(s.session_type, SessionType::Browser);
        assert_eq!(s.icon, 313);
        let SessionKind::Browser(b) = &s.kind else {
            panic!("expected browser kind");
        };
        assert_eq!(b.url, "https://192.0.2.50:8443");
        assert!(b.display_top_bar);
        assert!(b.display_address_bar);
        assert_eq!(b.engine, 3); // Edge
        assert!(b.edge_smartscreen);
    }

    #[test]
    fn unknown_type_keeps_raw_fields() {
        let line = format!("#109#99%host%22%{G2}#0# #-1");
        let s = parse_session_line("Mystery", "", &line).unwrap();
        assert_eq!(s.session_type, SessionType::Unknown);
        let SessionKind::Other { fields } = &s.kind else {
            panic!("expected other kind");
        };
        assert_eq!(fields[0], "99");
        assert_eq!(fields[1], "host");
    }

    #[test]
    fn reconnect_message_flag() {
        let line = format!(";  logout#109#0%h%22%u#{G2}#0# #-1");
        let s = parse_session_line("Logout", "", &line).unwrap();
        assert!(!s.display_reconnect_message);
    }
}
