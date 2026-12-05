//! PuTTY saved sessions → PXterm sessions (WBS 4.2.3.1).
//!
//! PuTTY keeps them in `HKCU\Software\SimonTatham\PuTTY\Sessions\<name>`, one
//! value per setting (`HostName`, `PortNumber`, `Protocol`, `UserName`,
//! `PublicKeyFile`, `SerialLine`, `SerialSpeed` …), names `%XX`-escaped
//! (PuTTY `windows/winstore.c`, `mungestr`). The whole key is kept in
//! `options.putty`; `.ppk` key paths work as they are (russh reads PPK v2/v3).

use serde_json::{Map, Value};

use crate::{Kind, Session, kind_from_protocol, mobaxterm::strip_secrets};

/// Imported PuTTY sessions land in this folder: PuTTY has no folders of its own.
pub const FOLDER: &str = "PuTTY";

/// One registry key: `key_name` as stored (escaped), values as strings and numbers.
/// `Default Settings` is PuTTY's template, not a session: `None`.
pub fn session(key_name: &str, values: Map<String, Value>) -> Option<Session> {
    let name = unmunge(key_name);
    if name == "Default Settings" {
        return None;
    }
    let text = |k: &str| values.get(k).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty());
    let protocol = text("Protocol").unwrap_or("ssh");
    let kind = kind_from_protocol(protocol);

    let mut s = Session::new(name, kind);
    s.folder = FOLDER.into();
    if kind == Kind::Serial {
        s.host = text("SerialLine").map(String::from);
    } else {
        // PuTTY accepts `user@host` in the host field.
        let host = text("HostName").unwrap_or_default();
        let (user, host) = match host.rsplit_once('@') {
            Some((u, h)) => (Some(u), h),
            None => (None, host),
        };
        s.host = Some(host.to_string()).filter(|h| !h.is_empty());
        s.user = text("UserName").or(user).map(String::from);
        s.port = values
            .get("PortNumber")
            .and_then(Value::as_u64)
            .and_then(|p| u16::try_from(p).ok())
            .filter(|p| *p > 0);
        s.key_path = text("PublicKeyFile").map(String::from);
    }
    let mut original = Value::Object(values);
    strip_secrets(&mut original);
    s.options.insert("putty".into(), original);
    Some(s)
}

/// `My%20server` → `My server` (inverse of PuTTY's `mungestr`).
pub fn unmunge(name: &str) -> String {
    let b = name.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| name.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Every PuTTY session of the current Windows user. No PuTTY installed = empty list.
#[cfg(windows)]
pub fn from_registry() -> std::io::Result<Vec<Session>> {
    from_registry_at(r"Software\SimonTatham\PuTTY\Sessions")
}

#[cfg(windows)]
fn from_registry_at(path: &str) -> std::io::Result<Vec<Session>> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, RegType};
    use winreg::types::FromRegValue;

    let root = match RegKey::predef(HKEY_CURRENT_USER).open_subkey(path) {
        Ok(k) => k,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let mut out = vec![];
    for key_name in root.enum_keys() {
        let key_name = key_name?;
        let key = root.open_subkey(&key_name)?;
        let mut values = Map::new();
        for v in key.enum_values() {
            let (name, raw) = v?;
            let value = match raw.vtype {
                RegType::REG_SZ | RegType::REG_EXPAND_SZ => String::from_reg_value(&raw).map(Value::from),
                RegType::REG_DWORD => u32::from_reg_value(&raw).map(Value::from),
                _ => continue,
            };
            if let Ok(value) = value {
                values.insert(name, value);
            }
        }
        out.extend(session(&key_name, values));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn values(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn ssh_session_keeps_fields_and_original() {
        let s = session(
            "web%201",
            values(json!({
                "HostName": "192.0.2.10", "PortNumber": 2222, "Protocol": "ssh",
                "UserName": "deploy", "PublicKeyFile": "C:\\keys\\web.ppk",
                "ProxyPassword": "secret", "TerminalType": "xterm"
            })),
        )
        .unwrap();
        assert_eq!(s.name, "web 1");
        assert_eq!(s.folder, FOLDER);
        assert_eq!(s.kind, Kind::Ssh);
        assert_eq!(s.host.as_deref(), Some("192.0.2.10"));
        assert_eq!(s.port, Some(2222));
        assert_eq!(s.user.as_deref(), Some("deploy"));
        assert_eq!(s.key_path.as_deref(), Some("C:\\keys\\web.ppk"));
        let kept = s.options["putty"].to_string();
        assert!(kept.contains("TerminalType") && !kept.contains("secret"), "{kept}");
    }

    #[test]
    fn user_in_host_field_and_other_protocols() {
        let s = session("a", values(json!({"HostName": "root@h", "Protocol": "telnet", "PortNumber": 23}))).unwrap();
        assert_eq!((s.kind, s.user.as_deref(), s.host.as_deref()), (Kind::Telnet, Some("root"), Some("h")));

        let s = session("b", values(json!({"Protocol": "serial", "SerialLine": "COM3", "SerialSpeed": 115200}))).unwrap();
        assert_eq!((s.kind, s.host.as_deref(), s.port), (Kind::Serial, Some("COM3"), None));

        let s = session("c", values(json!({"HostName": "h", "Protocol": "rlogin"}))).unwrap();
        assert_eq!(s.kind, Kind::Other);
    }

    #[test]
    fn default_settings_is_not_a_session() {
        assert!(session("Default%20Settings", Map::new()).is_none());
    }

    /// Real registry, in a throwaway key of our own (PuTTY's key is never touched).
    #[cfg(windows)]
    #[test]
    fn reads_sessions_from_the_registry() {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let root = format!(r"Software\PXterm-test-{}", std::process::id());
        let sessions = format!(r"{root}\Sessions");
        let (k, _) = hkcu.create_subkey(format!(r"{sessions}\my%20box")).unwrap();
        k.set_value("HostName", &"192.0.2.5").unwrap();
        k.set_value("PortNumber", &2200u32).unwrap();
        k.set_value("Protocol", &"ssh").unwrap();
        hkcu.create_subkey(format!(r"{sessions}\Default%20Settings")).unwrap();

        let got = from_registry_at(&sessions);
        let missing = from_registry_at(&format!(r"{root}
ope"));
        hkcu.delete_subkey_all(&root).unwrap();

        let got = got.unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].name.as_str(), got[0].host.as_deref(), got[0].port), ("my box", Some("192.0.2.5"), Some(2200)));
        assert!(missing.unwrap().is_empty());
    }

    #[test]
    fn unmunge_decodes_escapes_and_leaves_bad_ones() {
        assert_eq!(unmunge("a%2Eb%25c%5Cd"), "a.b%c\\d");
        assert_eq!(unmunge("100%"), "100%");
        assert_eq!(unmunge("x%zz"), "x%zz");
    }
}
