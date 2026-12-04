use std::path::PathBuf;

use pxterm_store::{Kind, Session, Store};

fn tmp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pxterm-store-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ssh(name: &str, host: &str) -> Session {
    let mut s = Session::new(name, Kind::Ssh);
    s.host = Some(host.into());
    s.port = Some(22);
    s.user = Some("root".into());
    s
}

#[test]
fn round_trip_survives_reopen() {
    let path = tmp_dir("rt").join("sessions.json");
    let a = ssh("web", "192.0.2.1");
    {
        let mut st = Store::open(&path).unwrap();
        assert!(st.sessions().is_empty(), "a missing file is an empty store");
        st.upsert(a.clone()).unwrap();
    }
    let st = Store::open(&path).unwrap();
    assert_eq!(st.sessions().len(), 1);
    let b = st.get(&a.id).unwrap();
    assert_eq!((b.name.as_str(), b.host.as_deref()), ("web", Some("192.0.2.1")));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"version\": 1"), "{text}");
}

#[test]
fn second_writer_is_refused_while_the_first_is_open() {
    let path = tmp_dir("lock").join("sessions.json");
    let first = Store::open(&path).unwrap();
    let err = Store::open(&path).err().expect("second open must fail");
    assert!(err.to_string().contains("another PXterm"), "{err}");
    drop(first);
    Store::open(&path).expect("free again once the first is closed");
}

#[test]
fn save_leaves_no_temporary_file_and_valid_json() {
    let dir = tmp_dir("atomic");
    let path = dir.join("sessions.json");
    let mut st = Store::open(&path).unwrap();
    for i in 0..20 {
        st.upsert(ssh(&format!("s{i}"), "192.0.2.2")).unwrap();
    }
    let names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(!names.iter().any(|n| n.ends_with(".tmp")), "{names:?}");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(v["sessions"].as_array().unwrap().len(), 20);
}

#[test]
fn newer_format_is_refused_and_damaged_file_is_not_overwritten() {
    let dir = tmp_dir("ver");
    let newer = dir.join("newer.json");
    std::fs::write(&newer, r#"{"version": 2, "sessions": []}"#).unwrap();
    let err = Store::open(&newer).err().unwrap();
    assert!(err.to_string().contains("newer PXterm"), "{err}");

    let damaged = dir.join("damaged.json");
    std::fs::write(&damaged, "{ not json").unwrap();
    let err = Store::open(&damaged).err().unwrap();
    assert!(err.to_string().contains("damaged"), "{err}");
    assert_eq!(std::fs::read_to_string(&damaged).unwrap(), "{ not json", "the user's file is kept as it was");
}

#[test]
fn delete_returns_the_session_for_undo_and_duplicate_gets_a_new_id() {
    let path = tmp_dir("crud").join("sessions.json");
    let mut st = Store::open(&path).unwrap();
    let a = ssh("db", "192.0.2.3");
    st.upsert(a.clone()).unwrap();

    let copy = st.duplicate(&a.id).unwrap().unwrap();
    assert_ne!(copy.id, a.id);
    assert_eq!(copy.name, "db (copy)");
    assert_eq!(copy.host, a.host);

    let removed = st.delete(&a.id).unwrap().unwrap();
    assert!(st.get(&a.id).is_none());
    st.upsert(removed).unwrap(); // undo
    assert!(st.get(&a.id).is_some());
    assert_eq!(st.sessions().len(), 2);

    st.touch(&a.id).unwrap();
    assert!(st.get(&a.id).unwrap().last_used.is_some());
}

#[test]
fn mobaxterm_import_keeps_folders_is_idempotent_and_holds_no_secrets() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../pxterm-import/tests/fixtures/reference.mxtsessions");
    let result = pxterm_import::convert::import_mobaxterm(&fixture, None, Some("u".into()), Some("h".into())).unwrap();
    let sessions = pxterm_store::mobaxterm::sessions(&result);
    assert_eq!(sessions.len(), result.sessions.len());
    assert!(sessions.iter().all(|s| !s.folder.contains('\\')), "folders use /");
    assert!(sessions.iter().all(|s| s.options.contains_key("mobaxterm")), "lossless record kept");
    let ssh = sessions.iter().find(|s| s.kind == Kind::Ssh).expect("the fixture has an SSH session");
    assert_eq!(ssh.host.as_deref(), Some("192.0.2.10"));
    assert_eq!(ssh.user.as_deref(), Some("testuser"));

    let path = tmp_dir("import").join("sessions.json");
    let mut st = Store::open(&path).unwrap();
    let n = sessions.len();
    assert_eq!(st.add_imported(sessions.clone()).unwrap(), (n, 0));
    assert_eq!(st.add_imported(pxterm_store::mobaxterm::sessions(&result)).unwrap(), (0, n), "second import adds nothing");

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("\"password\""), "no password field in the sessions file");
}

/// MobaXterm keeps the SFTP proxy password inside the session line: it must
/// not reach the sessions file through the kept import record.
#[test]
fn sftp_proxy_password_never_reaches_the_sessions_file() {
    const G2: &str = "MobaFont%10%0%0%-1%15%236,236,236%30,30,30%180,180,192%0%-1%0%%xterm%-1%0%_Std_Colors_0_%80%24%0%1%-1%<none>%%0%0%-1%-1";
    let fields = [
        "7", "192.0.2.40", "22", "sftpuser", "-1", "0", "/upload", "0", "0", "", "0", "", "1080", "",
        "S3CRET-proxy-pw", "", "-1",
    ];
    let line = format!("#140#{}#{G2}#0# #-1", fields.join("%"));
    let parsed = pxterm_import::session::parse_session_line("Proxy SFTP", "", &line).unwrap();
    assert!(
        serde_json::to_string(&parsed).unwrap().contains("S3CRET-proxy-pw"),
        "precondition: the parser keeps the proxy password"
    );
    let result = pxterm_import::convert::ImportResult { sessions: vec![parsed], folders: vec![], credentials: vec![] };

    let path = tmp_dir("proxypw").join("sessions.json");
    let mut st = Store::open(&path).unwrap();
    st.add_imported(pxterm_store::mobaxterm::sessions(&result)).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("S3CRET-proxy-pw"), "proxy password leaked into the sessions file");
}
