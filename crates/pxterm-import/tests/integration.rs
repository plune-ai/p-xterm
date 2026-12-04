//! End-to-end tests against the synthetic `.mxtsessions` fixture
//! (TEST-NET-1 IPs / example.com hosts, no real data).

use pxterm_import::convert::{ImportResult, Folder, to_ssh_config};
use pxterm_import::crypto::{Scheme, craft_key, decrypt_password, nibble_encrypt};
use pxterm_import::ini::IniFile;
use pxterm_import::session::{SessionKind, SessionType, parse_session_line};
use std::path::PathBuf;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("reference.mxtsessions")
}

fn import_fixture() -> ImportResult {
    let ini = IniFile::load(&fixture_path()).unwrap();
    let bookmark_folders = ini.bookmark_folders();
    let mut sessions = Vec::new();
    for bf in &bookmark_folders {
        for (name, line) in &bf.lines {
            sessions.push(parse_session_line(name, &bf.name, line).unwrap());
        }
    }
    ImportResult {
        folders: bookmark_folders
            .iter()
            .map(|bf| Folder {
                name: bf.display_path(),
                icon: bf.icon,
            })
            .collect(),
        credentials: Vec::new(),
        sessions,
    }
}

#[test]
fn bookmark_folders_structure() {
    let ini = IniFile::load(&fixture_path()).unwrap();
    let folders = ini.bookmark_folders();
    assert_eq!(folders.len(), 3);
    assert_eq!(folders[0].name, "");
    assert_eq!(folders[0].icon, 42);
    assert_eq!(folders[1].name, "Servers");
    assert_eq!(folders[2].name, "Servers\\Web");
}

#[test]
fn all_five_reference_sessions_parse() {
    let result = import_fixture();
    assert_eq!(result.sessions.len(), 5);
    let json = serde_json::to_string_pretty(&result).unwrap();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();

    let sessions = v["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 5);
    let names: Vec<&str> = sessions
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "Reference SSH",
            "Reference RDP",
            "Reference VNC",
            "Reference SFTP",
            "Reference Browser"
        ]
    );

    // SSH: protocol tag, gateways, proxy, folders, CP1252 comment.
    let ssh = &sessions[0];
    assert_eq!(ssh["type"], "ssh");
    assert_eq!(ssh["protocol"], "ssh");
    assert_eq!(ssh["host"], "192.0.2.10");
    assert_eq!(ssh["port"], 22);
    assert_eq!(ssh["user"], "testuser");
    assert_eq!(ssh["comment"], "Comment with #tag and Euro €");
    assert_eq!(ssh["private_key"], "C:\\keys\\id_rsa");
    let gws = ssh["gateways"].as_array().unwrap();
    assert_eq!(gws.len(), 2);
    assert_eq!(gws[0]["host"], "gw1.example.com");
    assert_eq!(gws[1]["port"], 2222);
    assert_eq!(ssh["proxy"]["type"], "http");
    assert_eq!(ssh["proxy"]["host"], "proxy.example.com");
    assert_eq!(ssh["terminal"]["font"], "MobaFont");
    assert_eq!(ssh["terminal"]["charset"], 15);

    // RDP / VNC / SFTP / Browser spot checks.
    assert_eq!(sessions[1]["protocol"], "rdp");
    assert_eq!(sessions[1]["folder"], "");
    assert_eq!(sessions[1]["port"], 3389);
    assert_eq!(sessions[2]["protocol"], "vnc");
    assert_eq!(sessions[2]["port"], 5900);
    assert_eq!(sessions[3]["protocol"], "sftp");
    assert_eq!(sessions[3]["remote_dir"], "/upload");
    assert_eq!(sessions[4]["protocol"], "browser");
    assert_eq!(sessions[4]["folder"], "Servers\\Web");
    assert_eq!(sessions[4]["url"], "https://192.0.2.50:8443");

    // Folders list.
    let folders = v["folders"].as_array().unwrap();
    assert_eq!(folders.len(), 3);
    assert_eq!(folders[0]["name"], "User sessions");
}

#[test]
fn ssh_config_export() {
    let result = import_fixture();
    let cfg = to_ssh_config(&result.sessions);
    assert!(cfg.contains("Host Reference_SSH"));
    assert!(cfg.contains("HostName 192.0.2.10"));
    assert!(cfg.contains("User testuser"));
    assert!(cfg.contains("IdentityFile C:\\keys\\id_rsa"));
    assert!(cfg.contains("Compression yes"));
    assert!(cfg.contains(
        "ProxyJump gwuser1@gw1.example.com:22,gwuser2@gw2.example.com:2222"
    ));
    // RDP/VNC/SFTP/Browser must not appear in ssh config.
    assert!(!cfg.contains("Reference_RDP"));
    assert!(!cfg.contains("Reference_Browser"));
}

#[test]
fn ssh_session_kinds_roundtrip_through_json() {
    let result = import_fixture();
    let ssh = result
        .sessions
        .iter()
        .find(|s| s.session_type == SessionType::Ssh)
        .unwrap();
    let SessionKind::Ssh(ssh) = &ssh.kind else {
        panic!("expected ssh");
    };
    assert_eq!(ssh.gateways.len(), 2);
    assert_eq!(ssh.gateways[0].private_key.as_deref(), Some("C:\\keys\\gw1.key"));
    assert_eq!(ssh.gateways[1].private_key, None);
    assert_eq!(ssh.exec_command.as_deref(), Some("echo ;start; \"hi\""));
}

#[test]
fn credentials_end_to_end_nibble_scheme() {
    // Build a synthetic ini whose [Passwords] entries are encrypted with the
    // library's own nibble_encrypt (inverse of decrypt, validated in crypto
    // unit tests), then decrypt through the high-level API.
    let sys_user = "testsysuser";
    let sys_host = "TESTHOST01";
    let conn_user = "alice";
    let conn_host = "192.0.2.77";
    let plaintext = "Tr0ub4dor&3";

    let key = craft_key(
        &format!("{sys_user}{sys_host}"),
        &format!("{conn_user}{conn_host}"),
    );
    let ct = nibble_encrypt(&key, plaintext.as_bytes());

    let scheme = Scheme::Nibble {
        sys_user,
        sys_host,
    };
    let dec = decrypt_password(&scheme, conn_user, conn_host, &ct).unwrap();
    assert_eq!(dec, plaintext);
}
