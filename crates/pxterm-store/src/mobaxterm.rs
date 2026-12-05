//! MobaXterm import result → PXterm sessions. Lossless: the whole parsed
//! record is kept in `options.mobaxterm`, the common fields are lifted out.

use pxterm_import::convert::ImportResult;
use pxterm_import::session::SessionKind;

use crate::{Kind, Session};

pub fn sessions(result: &ImportResult) -> Vec<Session> {
    result
        .sessions
        .iter()
        .map(|m| {
            let (kind, host, port, user, key_path) = match &m.kind {
                SessionKind::Ssh(s) => (Kind::Ssh, Some(s.host.clone()), s.port, s.user.clone(), s.private_key.clone()),
                SessionKind::Sftp(s) => (Kind::Sftp, Some(s.host.clone()), s.port, s.user.clone(), None),
                SessionKind::Rdp(s) => (Kind::Rdp, Some(s.host.clone()), s.port, s.user.clone(), None),
                SessionKind::Vnc(s) => (Kind::Vnc, Some(s.host.clone()), s.port, None, None),
                SessionKind::Browser(s) => (Kind::Browser, Some(s.url.clone()), None, None, None),
                SessionKind::Other { .. } => (Kind::Other, None, None, None, None),
            };
            let mut s = Session::new(m.name.clone(), kind);
            s.folder = m.folder.replace('\\', "/").trim_matches('/').to_string();
            s.host = host.filter(|h| !h.is_empty());
            s.port = port;
            s.user = user.filter(|u| !u.is_empty());
            s.key_path = key_path.filter(|k| !k.is_empty());
            if let Ok(mut v) = serde_json::to_value(m) {
                strip_secrets(&mut v);
                s.options.insert("mobaxterm".into(), v);
            }
            s
        })
        .collect()
}

/// SSH login a `[Passwords]` entry belongs to: `ssh22:user@host` → (user, host, 22).
/// Entries for other protocols (`rdp:`, `telnet:` …) and global credentials give `None`:
/// PXterm has no session of theirs to use them with yet.
pub fn ssh_password_target(id: &str) -> Option<(String, String, u16)> {
    let (prefix, rest) = id.split_once(':')?;
    let port = match prefix.strip_prefix("ssh")? {
        "" => 22,
        digits => digits.parse().ok()?,
    };
    let (user, host) = rest.split_once('@')?;
    (!user.is_empty() && !host.is_empty()).then(|| (user.to_string(), host.to_string(), port))
}

/// Secrets never go into the sessions file: drop every field whose name ends in
/// `password` (MobaXterm's SFTP proxy, PuTTY's `ProxyPassword`, mRemoteNG's
/// `Password` and `RDGatewayPassword` …) from the kept record.
pub(crate) fn strip_secrets(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(map) => {
            map.retain(|k, _| !k.to_ascii_lowercase().ends_with("password"));
            map.values_mut().for_each(strip_secrets);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(strip_secrets),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ssh_password_target_reads_port_and_skips_other_protocols() {
        use super::ssh_password_target as t;
        assert_eq!(t("ssh22:root@192.0.2.1"), Some(("root".into(), "192.0.2.1".into(), 22)));
        assert_eq!(t("ssh2222:tester@127.0.0.1"), Some(("tester".into(), "127.0.0.1".into(), 2222)));
        assert_eq!(t("ssh:u@h"), Some(("u".into(), "h".into(), 22)));
        assert_eq!(t("rdp:admin@192.0.2.20"), None);
        assert_eq!(t("telnet23:u@h"), None);
        assert_eq!(t("plain-credential-name"), None);
        assert_eq!(t("ssh22:@h"), None);
    }

    #[test]
    fn strip_secrets_removes_nested_passwords_only() {
        let mut v = serde_json::json!({
            "host": "h",
            "edge_stored_passwords": true,
            "proxy": {"kind": "http", "password": "p1", "login": "l"},
            "hops": [{"Password": "p2", "host": "g"}],
            "RDGatewayPassword": "p3"
        });
        super::strip_secrets(&mut v);
        let s = v.to_string();
        assert!(!s.contains("p1") && !s.contains("p2") && !s.contains("p3"), "{s}");
        assert!(s.contains("edge_stored_passwords") && s.contains("\"login\""), "{s}");
    }
}
