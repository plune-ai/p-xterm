//! Live tests against the disposable server from `tools/test-sshd`.
//! Run: `bash tools/test-sshd/up.sh`, then
//! `PXTERM_TEST_SSHD=127.0.0.1:2222 cargo test -p pxterm-ssh --test live_sshd`.
//! Without `PXTERM_TEST_SSHD` every test returns early (CI sets it).

use std::path::{Path, PathBuf};
use std::time::Duration;

use pxterm_ssh::{Auth, ConnectConfig, ConnectError, Event, connect};
use tokio::sync::mpsc::UnboundedReceiver;

const USER: &str = "tester";
const PASSWORD: &str = "tester-pass";

fn target() -> Option<(String, u16)> {
    let v = std::env::var("PXTERM_TEST_SSHD").ok()?;
    let (h, p) = v.rsplit_once(':')?;
    Some((h.to_string(), p.parse().ok()?))
}

fn keys_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/test-sshd/keys")
}

fn known_hosts(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("pxterm-live-{name}-{}", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

fn cfg(host: &str, port: u16, auth: Auth, kh: &Path, trust: Option<String>) -> ConnectConfig {
    ConnectConfig {
        host: host.into(),
        port,
        username: USER.into(),
        auth,
        known_hosts: kh.to_path_buf(),
        trust_fingerprint: trust,
        connect_timeout: Duration::from_secs(10),
        cols: 80,
        rows: 24,
    }
}

/// First connection: refused as unknown, then accepted with the shown fingerprint.
async fn trust_host(host: &str, port: u16, kh: &Path) -> String {
    let err = connect(cfg(host, port, Auth::Password(PASSWORD.into()), kh, None))
        .await
        .err()
        .expect("an unknown host must not connect silently");
    let ConnectError::HostKeyUnknown { fingerprint, .. } = err else {
        panic!("expected HostKeyUnknown, got {err}");
    };
    assert!(fingerprint.starts_with("SHA256:"));
    fingerprint
}

async fn read_until(rx: &mut UnboundedReceiver<Event>, needle: &str) -> String {
    let mut out = String::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !out.contains(needle) {
        match tokio::time::timeout_at(deadline, rx.recv()).await {
            Ok(Some(Event::Data(d))) => out.push_str(&String::from_utf8_lossy(&d)),
            Ok(Some(_)) => {}
            Ok(None) | Err(_) => panic!("did not see {needle:?}; got {out:?}"),
        }
    }
    out
}

#[tokio::test]
async fn password_shell_echo_resize_exit() {
    let Some((host, port)) = target() else { return };
    let kh = known_hosts("pw");
    let fp = trust_host(&host, port, &kh).await;
    let (s, mut rx) = connect(cfg(&host, port, Auth::Password(PASSWORD.into()), &kh, Some(fp)))
        .await
        .unwrap();

    // `$((40+2))` so the echoed command line itself does not contain the needle.
    s.write(b"echo pxterm-$((40+2))\n").await.unwrap();
    read_until(&mut rx, "pxterm-42").await;

    s.resize(100, 30).await.unwrap();
    s.write(b"stty size\n").await.unwrap();
    read_until(&mut rx, "30 100").await;

    s.write(b"exit 7\n").await.unwrap();
    let mut seen = vec![];
    while let Ok(Some(ev)) = tokio::time::timeout(Duration::from_secs(10), rx.recv()).await {
        if !matches!(ev, Event::Data(_)) {
            seen.push(ev.clone());
        }
        if ev == Event::Closed {
            break;
        }
    }
    assert_eq!(seen, vec![Event::ExitStatus(7), Event::Closed]);

    // Trusted now: a second connection needs no fingerprint.
    let (s2, _rx2) = connect(cfg(&host, port, Auth::Password(PASSWORD.into()), &kh, None))
        .await
        .expect("a recorded host connects without a dialog");
    s2.close().await;
    let _ = std::fs::remove_file(&kh);
}

async fn key_login(file: &str) {
    key_login_with(file, None).await;
}

async fn key_login_with(file: &str, passphrase: Option<&str>) {
    let Some((host, port)) = target() else { return };
    let kh = known_hosts(file);
    let fp = trust_host(&host, port, &kh).await;
    let pem = std::fs::read_to_string(keys_dir().join(file)).expect("run tools/test-sshd/up.sh first");
    let passphrase = passphrase.map(String::from);
    let (s, mut rx) = connect(cfg(&host, port, Auth::Key { pem, passphrase }, &kh, Some(fp)))
        .await
        .unwrap();
    s.write(b"echo key-$((1+1))\n").await.unwrap();
    read_until(&mut rx, "key-2").await;
    s.close().await;
    let _ = std::fs::remove_file(&kh);
}

#[tokio::test]
async fn ed25519_key_login() {
    key_login("id_ed25519").await;
}

#[tokio::test]
async fn rsa_pem_key_login() {
    key_login("id_rsa").await;
}

// PuTTY keys load as they are, no conversion step: russh reads `PuTTY-User-Key-File-2/3`.
#[tokio::test]
async fn ppk_v3_key_login() {
    key_login("id_ed25519.ppk").await;
}

#[tokio::test]
async fn ppk_v3_encrypted_key_login() {
    key_login_with("id_ed25519_enc.ppk", Some("pxterm-ppk")).await;
}

#[tokio::test]
async fn ppk_v2_rsa_key_login() {
    key_login("id_rsa.ppk2").await;
}

#[tokio::test]
async fn wrong_password_is_rejected() {
    let Some((host, port)) = target() else { return };
    let kh = known_hosts("wrongpw");
    let fp = trust_host(&host, port, &kh).await;
    let err = connect(cfg(&host, port, Auth::Password("wrong".into()), &kh, Some(fp)))
        .await
        .err()
        .unwrap();
    assert!(matches!(err, ConnectError::AuthRejected), "{err}");
    let _ = std::fs::remove_file(&kh);
}

#[tokio::test]
async fn closed_port_is_unreachable() {
    let Some((host, _)) = target() else { return };
    let kh = known_hosts("closed");
    let err = connect(cfg(&host, 1, Auth::Password(PASSWORD.into()), &kh, None))
        .await
        .err()
        .unwrap();
    assert!(matches!(err, ConnectError::Unreachable(_)), "{err}");
}

#[tokio::test]
async fn unroutable_host_times_out() {
    if target().is_none() {
        return;
    }
    let kh = known_hosts("timeout");
    let mut c = cfg("192.0.2.1", 22, Auth::Password(PASSWORD.into()), &kh, None);
    c.connect_timeout = Duration::from_secs(2);
    let started = std::time::Instant::now();
    let err = connect(c).await.err().unwrap();
    // Some networks answer «unreachable» at once instead of dropping packets.
    assert!(matches!(err, ConnectError::Timeout(_) | ConnectError::Unreachable(_)), "{err}");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[tokio::test]
async fn changed_host_key_is_refused_then_replaced() {
    let Some((host, port)) = target() else { return };
    let kh = known_hosts("changed");
    let fp = trust_host(&host, port, &kh).await;
    let (s, _rx) = connect(cfg(&host, port, Auth::Password(PASSWORD.into()), &kh, Some(fp.clone())))
        .await
        .unwrap();
    s.close().await;
    // Simulate a server whose key changed: record a different key of the same algorithm.
    let line = std::fs::read_to_string(&kh).unwrap();
    let algo = line.split_whitespace().nth(1).unwrap().to_string();
    let other = std::process::Command::new("ssh-keygen")
        .args(["-q", "-t", if algo == "ssh-ed25519" { "ed25519" } else { "ecdsa" }])
        .args(["-N", "", "-C", "", "-f"])
        .arg(kh.with_extension("fake"))
        .status();
    assert!(other.unwrap().success(), "ssh-keygen is needed for this test");
    let fake_pub = std::fs::read_to_string(kh.with_extension("fake.pub")).unwrap();
    let host_field = line.split_whitespace().next().unwrap();
    std::fs::write(&kh, format!("{host_field} {}", fake_pub.trim())).unwrap();
    let _ = std::fs::remove_file(kh.with_extension("fake"));
    let _ = std::fs::remove_file(kh.with_extension("fake.pub"));
    if fake_pub.split_whitespace().next() != Some(algo.as_str()) {
        panic!("negotiated host key algorithm {algo} has no fake generator in this test");
    }

    let err = connect(cfg(&host, port, Auth::Password(PASSWORD.into()), &kh, None))
        .await
        .err()
        .unwrap();
    let ConnectError::HostKeyChanged { fingerprint, .. } = err else {
        panic!("expected HostKeyChanged, got {err}");
    };
    assert_eq!(fingerprint, fp, "the warning shows the server's real key");

    // The user confirms the replacement in the dialog.
    let (s, _rx) = connect(cfg(&host, port, Auth::Password(PASSWORD.into()), &kh, Some(fp)))
        .await
        .unwrap();
    s.close().await;
    let text = std::fs::read_to_string(&kh).unwrap();
    assert_eq!(text.lines().count(), 1, "the stale key is gone: {text}");
    let _ = std::fs::remove_file(&kh);
}

/// A second channel on the same connection (as the SFTP panel opens) must not
/// leak its output, exit status or close into the shell's events.
#[tokio::test]
async fn side_channel_does_not_leak_into_the_shell() {
    let Some((host, port)) = target() else { return };
    let kh = known_hosts("side");
    let fp = trust_host(&host, port, &kh).await;
    let (s, mut rx) = connect(cfg(&host, port, Auth::Password(PASSWORD.into()), &kh, Some(fp)))
        .await
        .unwrap();

    let mut side = s.handle().channel_open_session().await.unwrap();
    side.exec(true, "echo side-$((1+1)); exit 3").await.unwrap();
    let mut side_out = String::new();
    while let Some(msg) = side.wait().await {
        if let pxterm_ssh::russh::ChannelMsg::Data { data } = msg {
            side_out.push_str(&String::from_utf8_lossy(&data));
        }
    }
    assert!(side_out.contains("side-2"), "the side channel itself works: {side_out:?}");

    s.write(b"echo shell-$((2+2))\n").await.unwrap();
    let out = read_until(&mut rx, "shell-4").await;
    assert!(!out.contains("side-2"), "side output leaked into the shell: {out:?}");
    while let Ok(ev) = rx.try_recv() {
        assert!(matches!(ev, Event::Data(_)), "side channel event leaked: {ev:?}");
    }
    s.close().await;
    let _ = std::fs::remove_file(&kh);
}

/// Needs a running agent holding `tools/test-sshd/keys/id_ed25519`
/// (CI: `ssh-agent` + `ssh-add`) and `PXTERM_TEST_AGENT=1`.
#[tokio::test]
async fn agent_login() {
    let Some((host, port)) = target() else { return };
    if std::env::var("PXTERM_TEST_AGENT").as_deref() != Ok("1") {
        return;
    }
    let kh = known_hosts("agent");
    let fp = trust_host(&host, port, &kh).await;
    let (s, mut rx) = connect(cfg(&host, port, Auth::Agent, &kh, Some(fp))).await.unwrap();
    s.write(b"echo agent-$((3+4))\n").await.unwrap();
    read_until(&mut rx, "agent-7").await;
    s.close().await;
    let _ = std::fs::remove_file(&kh);
}

/// Concurrent terminal writes and sftp channel opens must not deadlock:
/// the SFTP panel lists and transfers while the user keeps typing.
#[tokio::test]
async fn writes_and_sftp_channel_opens_do_not_deadlock() {
    let Some((host, port)) = target() else { return };
    let kh = known_hosts("race");
    let fp = trust_host(&host, port, &kh).await;
    let (s, mut rx) = connect(cfg(&host, port, Auth::Password(PASSWORD.into()), &kh, Some(fp)))
        .await
        .unwrap();
    let reader = tokio::spawn(async move { while rx.recv().await.is_some() {} });
    // Regression: russh blocks the whole session task when a channel's
    // unread incoming queue (100 messages) fills; 200 iterations of echoed
    // input plus channel churn go far beyond that, and the concurrent
    // channel_open must still answer.
    let work = async {
        for i in 0..200u32 {
            let line = format!("echo race-{i}\r");
            let (w, c) = tokio::join!(
                s.write(line.as_bytes()),
                async {
                    let ch = s.handle().channel_open_session().await.map_err(|e| format!("open at {i}: {e}"))?;
                    ch.request_subsystem(true, "sftp").await.map_err(|e| format!("subsystem at {i}: {e}"))?;
                    ch.close().await.map_err(|e| format!("close at {i}: {e}"))?;
                    Ok::<_, String>(())
                }
            );
            w.unwrap();
            c.unwrap();
        }
    };
    tokio::time::timeout(Duration::from_secs(30), work)
        .await
        .expect("terminal writes concurrent with sftp channel opens deadlocked");
    s.close().await;
    reader.abort();
}

/// With a modern server (OpenSSH 9.9+) the session key must be agreed over a
/// post-quantum hybrid exchange (ML-KEM, NIST FIPS 203) — protection against
/// "store now, decrypt later". russh has no API for the negotiated kex, so we
/// assert on the sshd debug log: `PXTERM_TEST_SSHD_DOCKER=<container>` names
/// the disposable server whose stderr carries `kex: algorithm: ...`.
#[tokio::test]
async fn negotiates_post_quantum_key_exchange() {
    let Some((host, port)) = target() else { return };
    let Ok(container) = std::env::var("PXTERM_TEST_SSHD_DOCKER") else {
        return;
    };
    let kh = known_hosts("pq");
    let fp = trust_host(&host, port, &kh).await;
    let (s, mut rx) = connect(cfg(&host, port, Auth::Password(PASSWORD.into()), &kh, Some(fp)))
        .await
        .unwrap();
    s.write(b"echo pq-ok\n").await.unwrap();
    read_until(&mut rx, "pq-ok").await;
    s.close().await;
    let _ = std::fs::remove_file(&kh);
    let logs = std::process::Command::new("docker")
        .args(["logs", "--since", "1m", &container])
        .output()
        .expect("docker logs failed");
    let text = String::from_utf8_lossy(&logs.stderr).into_owned()
        + &String::from_utf8_lossy(&logs.stdout);
    assert!(
        text.contains("kex: algorithm: mlkem768x25519-sha256")
            || text.contains("kex: algorithm: sntrup761x25519-sha512"),
        "expected a post-quantum hybrid kex in the sshd log, got none:\n{text}"
    );
}
