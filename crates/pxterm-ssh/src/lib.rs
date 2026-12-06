//! PXterm SSH core: connect with host-key trust, authenticate, open a PTY shell.
//! No GUI dependencies: output goes to an mpsc channel the caller drains.

pub mod known_hosts;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::client::{self, Handle};
use russh::keys::agent::AgentIdentity;
use russh::keys::agent::client::AgentClient;
use russh::keys::{PrivateKeyWithHashAlg, PublicKeyOrCertificate, decode_secret_key};
use russh::{Channel, ChannelId, ChannelWriteHalf};
use tokio::sync::mpsc;

pub use known_hosts::HostKeyStatus;
pub use russh;

pub enum Auth {
    Password(String),
    Key { pem: String, passphrase: Option<String> },
    /// Keys held by a running SSH agent (ssh-agent, Windows OpenSSH agent, Pageant).
    Agent,
}

pub struct ConnectConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: Auth,
    /// PXterm's own known_hosts file (OpenSSH format).
    pub known_hosts: PathBuf,
    /// Fingerprint the user accepted in the trust dialog. When the server
    /// presents exactly this key, it is recorded (new host) or replaces the
    /// recorded one (changed key). Any other unknown or changed key is refused.
    pub trust_fingerprint: Option<String>,
    pub connect_timeout: Duration,
    pub cols: u32,
    pub rows: u32,
}

/// Output of a shell session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Data(Vec<u8>),
    ExitStatus(u32),
    /// The channel is closed: the session is over.
    Closed,
}

#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("connection timed out after {0:?}")]
    Timeout(Duration),
    #[error("cannot reach the server: {0}")]
    Unreachable(String),
    #[error("unknown host key {algorithm} {fingerprint}: confirm it to connect")]
    HostKeyUnknown { algorithm: String, fingerprint: String },
    #[error(
        "HOST KEY CHANGED: the server now presents {algorithm} {fingerprint}. \
         This can be a man-in-the-middle attack; the connection was refused"
    )]
    HostKeyChanged { algorithm: String, fingerprint: String },
    #[error("authentication failed: the server rejected the credentials")]
    AuthRejected,
    #[error("SSH agent: {0}")]
    Agent(String),
    #[error("invalid private key: {0}")]
    InvalidKey(String),
    #[error("cannot update known_hosts: {0}")]
    KnownHosts(std::io::Error),
    #[error("ssh error: {0}")]
    Ssh(#[from] russh::Error),
}

/// russh event handler of a PXterm session (fields are private).
pub struct Handler {
    host: String,
    port: u16,
    known_hosts: PathBuf,
    trust_fingerprint: Option<String>,
    refusal: Arc<Mutex<Option<ConnectError>>>,
    events: mpsc::UnboundedSender<Event>,
    shell: Arc<Mutex<Option<ChannelId>>>,
}

impl client::Handler for Handler {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = key else {
            // ponytail: host certificates (@cert-authority) not supported yet; refuse rather than trust.
            *self.refusal.lock().unwrap() = Some(ConnectError::Unreachable(
                "the server presented a host certificate, which PXterm does not verify yet".into(),
            ));
            return Ok(false);
        };
        let status = known_hosts::check(&self.known_hosts, &self.host, self.port, key)
            .map_err(russh::Error::IO)?;
        if status == HostKeyStatus::Trusted {
            return Ok(true);
        }
        let fingerprint = known_hosts::fingerprint(key);
        if self.trust_fingerprint.as_deref() == Some(fingerprint.as_str()) {
            if let Err(e) = known_hosts::trust(&self.known_hosts, &self.host, self.port, key) {
                *self.refusal.lock().unwrap() = Some(ConnectError::KnownHosts(e));
                return Ok(false);
            }
            return Ok(true);
        }
        let algorithm = key.algorithm().to_string();
        *self.refusal.lock().unwrap() = Some(match status {
            HostKeyStatus::Changed => ConnectError::HostKeyChanged { algorithm, fingerprint },
            _ => ConnectError::HostKeyUnknown { algorithm, fingerprint },
        });
        Ok(false)
    }

    // russh calls these for every channel of the connection (SFTP included):
    // only the shell channel feeds the terminal.
    async fn data(&mut self, ch: ChannelId, data: &[u8], _: &mut client::Session) -> Result<(), Self::Error> {
        self.emit(ch, Event::Data(data.to_vec()));
        Ok(())
    }

    async fn extended_data(
        &mut self,
        ch: ChannelId,
        _: u32,
        data: &[u8],
        _: &mut client::Session,
    ) -> Result<(), Self::Error> {
        self.emit(ch, Event::Data(data.to_vec()));
        Ok(())
    }

    async fn exit_status(&mut self, ch: ChannelId, code: u32, _: &mut client::Session) -> Result<(), Self::Error> {
        self.emit(ch, Event::ExitStatus(code));
        Ok(())
    }

    async fn channel_close(&mut self, ch: ChannelId, _: &mut client::Session) -> Result<(), Self::Error> {
        self.emit(ch, Event::Closed);
        Ok(())
    }
}

impl Handler {
    fn emit(&self, ch: ChannelId, ev: Event) {
        if *self.shell.lock().unwrap() == Some(ch) {
            let _ = self.events.send(ev);
        }
    }
}

/// A live shell session.
pub struct Session {
    handle: Handle<Handler>,
    writer: ChannelWriteHalf<client::Msg>,
}

impl Session {
    pub fn handle(&self) -> &Handle<Handler> {
        &self.handle
    }

    pub async fn write(&self, data: &[u8]) -> Result<(), russh::Error> {
        self.writer.data_bytes(data.to_vec()).await
    }

    pub async fn resize(&self, cols: u32, rows: u32) -> Result<(), russh::Error> {
        self.writer.window_change(cols, rows, 0, 0).await
    }

    pub async fn close(&self) {
        let _ = self.writer.eof().await;
        let _ = self.writer.close().await;
        let _ = self
            .handle
            .disconnect(russh::Disconnect::ByApplication, "", "en")
            .await;
    }
}

/// Connect, check the host key, authenticate and start a PTY shell.
/// Output arrives on the returned receiver until `Event::Closed`.
pub async fn connect(cfg: ConnectConfig) -> Result<(Session, mpsc::UnboundedReceiver<Event>), ConnectError> {
    let timeout = cfg.connect_timeout;
    tokio::time::timeout(timeout, connect_inner(cfg))
        .await
        .map_err(|_| ConnectError::Timeout(timeout))?
}

async fn connect_inner(cfg: ConnectConfig) -> Result<(Session, mpsc::UnboundedReceiver<Event>), ConnectError> {
    let (tx, rx) = mpsc::unbounded_channel();
    let refusal = Arc::new(Mutex::new(None));
    let shell = Arc::new(Mutex::new(None));
    let handler = Handler {
        host: cfg.host.clone(),
        port: cfg.port,
        known_hosts: cfg.known_hosts.clone(),
        trust_fingerprint: cfg.trust_fingerprint.clone(),
        refusal: refusal.clone(),
        events: tx,
        shell: shell.clone(),
    };
    let config = Arc::new(client::Config {
        keepalive_interval: Some(Duration::from_secs(60)),
        ..Default::default()
    });
    let mut handle = match client::connect(config, (cfg.host.as_str(), cfg.port), handler).await {
        Ok(h) => h,
        Err(e) => {
            if let Some(why) = refusal.lock().unwrap().take() {
                return Err(why);
            }
            return Err(match e {
                russh::Error::IO(io) => ConnectError::Unreachable(io.to_string()),
                other => ConnectError::Ssh(other),
            });
        }
    };

    let ok = match cfg.auth {
        Auth::Password(pw) => handle.authenticate_password(cfg.username, pw).await?.success(),
        Auth::Key { pem, passphrase } => {
            let key = decode_secret_key(&pem, passphrase.as_deref())
                .map_err(|e| ConnectError::InvalidKey(e.to_string()))?;
            // RSA keys must sign with rsa-sha2-*: modern OpenSSH refuses ssh-rsa (SHA-1).
            let hash = handle.best_supported_rsa_hash().await?.flatten();
            handle
                .authenticate_publickey(cfg.username, PrivateKeyWithHashAlg::new(Arc::new(key), hash))
                .await?
                .success()
        }
        Auth::Agent => agent_auth(&mut handle, &cfg.username).await?,
    };
    if !ok {
        return Err(ConnectError::AuthRejected);
    }

    let channel = handle.channel_open_session().await?;
    *shell.lock().unwrap() = Some(channel.id());
    channel
        .request_pty(true, "xterm-256color", cfg.cols, cfg.rows, 0, 0, &[])
        .await?;
    channel.request_shell(true).await?;
    // russh queues every incoming message of a channel into a bounded
    // per-channel buffer (`channel_buffer_size`, 100 by default) and blocks
    // the whole session task when it fills. Our data arrives through the
    // Handler callbacks, so nothing would ever read that queue: after ~100
    // echoed keystrokes or output lines the connection would freeze for
    // good — terminal writes, SFTP channels, everything. Drain it.
    let (mut drain, writer) = channel.split();
    tokio::spawn(async move { while drain.wait().await.is_some() {} });
    Ok((Session { handle, writer }, rx))
}

/// Try every key the SSH agent holds. Unix: `SSH_AUTH_SOCK`. Windows: the
/// OpenSSH agent service, then PuTTY's Pageant.
#[cfg(unix)]
async fn agent_auth(handle: &mut Handle<Handler>, user: &str) -> Result<bool, ConnectError> {
    let agent = AgentClient::connect_env()
        .await
        .map_err(|e| ConnectError::Agent(format!("no SSH agent is running (SSH_AUTH_SOCK): {e}")))?;
    try_agent_keys(handle, user, agent)
        .await?
        .ok_or_else(|| ConnectError::Agent("the SSH agent at SSH_AUTH_SOCK did not answer".into()))
}

#[cfg(windows)]
async fn agent_auth(handle: &mut Handle<Handler>, user: &str) -> Result<bool, ConnectError> {
    let mut answered = false;
    if let Ok(agent) = AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent").await {
        match try_agent_keys(handle, user, agent).await? {
            Some(true) => return Ok(true),
            Some(false) => answered = true,
            None => {}
        }
    }
    // Opening Pageant succeeds even when it is not running; only a reply proves it is there.
    if let Ok(agent) = AgentClient::connect_pageant().await {
        match try_agent_keys(handle, user, agent).await? {
            Some(true) => return Ok(true),
            Some(false) => answered = true,
            None => {}
        }
    }
    if !answered {
        return Err(ConnectError::Agent(
            "no SSH agent is running (Windows OpenSSH agent service or Pageant)".into(),
        ));
    }
    Ok(false)
}

/// `None` when the agent does not answer the identities request.
async fn try_agent_keys<S>(
    handle: &mut Handle<Handler>,
    user: &str,
    mut agent: AgentClient<S>,
) -> Result<Option<bool>, ConnectError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let Ok(ids) = agent.request_identities().await else {
        return Ok(None);
    };
    let hash = handle.best_supported_rsa_hash().await?.flatten();
    for id in ids {
        // ponytail: agent-held certificates are skipped; plain keys cover the usual setup.
        let AgentIdentity::PublicKey { key, .. } = id else { continue };
        let res = handle
            .authenticate_publickey_with(user, key, hash, &mut agent)
            .await
            .map_err(|e| ConnectError::Agent(e.to_string()))?;
        if res.success() {
            return Ok(Some(true));
        }
    }
    Ok(Some(false))
}
