//! mRemoteNG `confCons.xml`, its CSV export, and plain CSV → PXterm sessions (WBS 4.2.3.2).
//!
//! Formats as mRemoteNG writes them (`XmlConnectionNodeSerializer28`,
//! `CsvConnectionsSerializerMremotengFormat`): nested `<Node Type="Container|Connection">`
//! elements; CSV with `;`, RFC 4180 quoting and `Id`/`Parent`/`NodeType` columns.
//! A plain CSV (`,` or `;`) needs a `Name` or `Host` column; `Folder`, `Port`,
//! `User`/`Username`, `Protocol` are optional. Each record is kept whole in
//! `options.mremoteng` (or `options.csv`), passwords removed.

use std::collections::HashMap;
use std::io;

use quick_xml::{Reader, XmlVersion};
use quick_xml::events::{BytesStart, Event};
use serde_json::{Map, Value};

use crate::{Session, kind_from_protocol, mobaxterm::strip_secrets};

fn bad(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

pub fn from_xml(text: &str) -> io::Result<Vec<Session>> {
    let mut r = Reader::from_str(text);
    let mut folders: Vec<String> = vec![];
    // One entry per open <Node>: did it open a folder?
    let mut open: Vec<bool> = vec![];
    let mut out = vec![];
    loop {
        match r.read_event().map_err(bad)? {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "Connections" => {
                if attrs(&e)?.get("FullFileEncryption").and_then(Value::as_str) == Some("true") {
                    return Err(bad(
                        "this mRemoteNG file is fully encrypted; save it with «Encrypt complete connection file» off, or export to CSV",
                    ));
                }
            }
            Event::Start(e) if e.local_name().as_ref() == "Node" => {
                let a = attrs(&e)?;
                let is_folder = a.get("Type").and_then(Value::as_str) == Some("Container");
                if is_folder {
                    folders.push(a.get("Name").and_then(Value::as_str).unwrap_or_default().to_string());
                } else {
                    out.extend(session(a, &folders.join("/"), "mremoteng"));
                }
                open.push(is_folder);
            }
            Event::Empty(e) if e.local_name().as_ref() == "Node" => {
                let a = attrs(&e)?;
                if a.get("Type").and_then(Value::as_str) != Some("Container") {
                    out.extend(session(a, &folders.join("/"), "mremoteng"));
                }
            }
            Event::End(e) if e.local_name().as_ref() == "Node" => {
                if open.pop() == Some(true) {
                    folders.pop();
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

fn attrs(e: &BytesStart) -> io::Result<Map<String, Value>> {
    e.attributes()
        .map(|a| {
            let a = a.map_err(bad)?;
            let key: &str = a.key.as_ref();
            Ok((key.to_string(), Value::String(a.normalized_value(XmlVersion::Implicit1_0).map_err(bad)?.into_owned())))
        })
        .collect()
}

pub fn from_csv(text: &str) -> io::Result<Vec<Session>> {
    let text = text.trim_start_matches('\u{feff}');
    let sep = if text.lines().next().unwrap_or_default().contains(';') { ';' } else { ',' };
    let mut rows = parse_csv(text, sep).into_iter();
    let header = rows.next().ok_or_else(|| bad("the CSV file is empty"))?;
    let col = |names: &[&str]| header.iter().position(|h| names.iter().any(|n| h.trim().eq_ignore_ascii_case(n)));
    if col(&["Name", "Host", "Hostname"]).is_none() {
        return Err(bad("the CSV file needs a header row with a Name or Host column"));
    }
    let records: Vec<Map<String, Value>> = rows
        .map(|row| {
            header
                .iter()
                .zip(row)
                .filter(|(_, v)| !v.is_empty())
                .map(|(h, v)| (h.trim().to_string(), Value::String(v)))
                .collect()
        })
        .collect();
    let get = |r: &Map<String, Value>, k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();

    // mRemoteNG export: folders are rows with NodeType=Container, linked by Id/Parent.
    if col(&["NodeType"]).is_some() {
        let parents: HashMap<String, (String, String)> = records
            .iter()
            .filter(|r| get(r, "NodeType") == "Container")
            .map(|r| (get(r, "Id"), (get(r, "Name"), get(r, "Parent"))))
            .collect();
        let folder_of = |mut id: String| {
            let mut path = vec![];
            while let Some((name, parent)) = parents.get(&id) {
                if path.len() > parents.len() {
                    break; // a Parent cycle in a hand-edited file
                }
                path.push(name.clone());
                id = parent.clone();
            }
            path.reverse();
            path.join("/")
        };
        return Ok(records
            .into_iter()
            .filter(|r| get(r, "NodeType") == "Connection")
            .filter_map(|r| {
                let folder = folder_of(get(&r, "Parent"));
                session(r, &folder, "mremoteng")
            })
            .collect());
    }

    // Plain CSV: match columns by name, any letter case.
    Ok(records
        .into_iter()
        .filter_map(|r| {
            let pick = |names: &[&str]| {
                r.iter()
                    .find(|(k, _)| names.iter().any(|n| k.eq_ignore_ascii_case(n)))
                    .and_then(|(_, v)| v.as_str())
                    .map(String::from)
            };
            let mut norm = Map::new();
            for (key, names) in [
                ("Name", &["Name"][..]),
                ("Hostname", &["Hostname", "Host", "Address"]),
                ("Port", &["Port"]),
                ("Username", &["Username", "User"]),
                ("Protocol", &["Protocol"]),
            ] {
                if let Some(v) = pick(names) {
                    norm.insert(key.into(), Value::String(v));
                }
            }
            let folder = pick(&["Folder"]).unwrap_or_default();
            let folder = folder.split(['/', '\\']).map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/");
            let mut s = session(norm, &folder, "csv")?;
            s.options.insert("csv".into(), {
                let mut v = Value::Object(r);
                strip_secrets(&mut v);
                v
            });
            Some(s)
        })
        .collect())
}

/// One record (mRemoteNG attribute/column names) → session. `None` without a name or host.
fn session(record: Map<String, Value>, folder: &str, keep_as: &str) -> Option<Session> {
    let text = |k: &str| record.get(k).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty());
    let host = text("Hostname").map(String::from);
    let name = text("Name").map(String::from).or_else(|| host.clone())?;
    let mut s = Session::new(name, kind_from_protocol(text("Protocol").unwrap_or("ssh")));
    s.folder = folder.to_string();
    s.port = text("Port").and_then(|p| p.parse().ok()).filter(|p| *p > 0);
    s.user = text("Username").map(String::from);
    s.host = host;
    if keep_as == "mremoteng" {
        let mut original = Value::Object(record);
        strip_secrets(&mut original);
        s.options.insert(keep_as.into(), original);
    }
    Some(s)
}

/// RFC 4180 with a chosen separator: quoted fields may hold the separator,
/// line breaks and `""`. Blank lines are skipped.
fn parse_csv(text: &str, sep: char) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut field) = (vec![], vec![], String::new());
    let (mut quoted, mut chars) = (false, text.chars().peekable());
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') if field.is_empty() => quoted = true,
            (false, c) if c == sep => row.push(std::mem::take(&mut field)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                if row.iter().any(|f| !f.is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            (false, c) => field.push(c),
        }
    }
    row.push(field);
    if row.iter().any(|f| !f.is_empty()) {
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    const XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<mrng:Connections xmlns:mrng="http://mremoteng.org" Name="Connections" Export="false" EncryptionEngine="AES" BlockCipherMode="GCM" KdfIterations="10000" FullFileEncryption="false" Protected="abc" ConfVersion="2.8">
  <Node Name="Prod" Type="Container" Expanded="true" Descr="" Id="c1">
    <Node Name="Web &amp; API" Type="Container" Id="c2">
      <Node Name="web-1" Type="Connection" Descr="front" Id="n1" Username="deploy" Domain="" Password="ENCRYPTED==" Hostname="192.0.2.10" Protocol="SSH2" PuttySession="Default Settings" Port="2222" />
    </Node>
    <Node Name="dc" Type="Connection" Id="n2" Username="admin" Password="" Hostname="192.0.2.20" Protocol="RDP" Port="3389" RDGatewayPassword="gw-secret"></Node>
  </Node>
  <Node Name="Empty" Type="Container" Id="c3" />
  <Node Name="router" Type="Connection" Id="n3" Hostname="192.0.2.1" Protocol="Telnet" Port="23" />
</mrng:Connections>"#;

    #[test]
    fn xml_nested_folders_kinds_and_no_secrets() {
        let s = from_xml(XML).unwrap();
        let brief: Vec<_> = s.iter().map(|s| (s.folder.as_str(), s.name.as_str(), s.kind, s.port)).collect();
        assert_eq!(
            brief,
            [
                ("Prod/Web & API", "web-1", Kind::Ssh, Some(2222)),
                ("Prod", "dc", Kind::Rdp, Some(3389)),
                ("", "router", Kind::Telnet, Some(23)),
            ]
        );
        assert_eq!(s[0].user.as_deref(), Some("deploy"));
        let kept = serde_json::to_string(&s[0].options).unwrap() + &serde_json::to_string(&s[1].options).unwrap();
        assert!(kept.contains("PuttySession") && kept.contains("front"), "{kept}");
        assert!(!kept.contains("ENCRYPTED") && !kept.contains("gw-secret"), "{kept}");
    }

    #[test]
    fn fully_encrypted_xml_is_refused_with_a_hint() {
        let x = r#"<mrng:Connections xmlns:mrng="http://mremoteng.org" FullFileEncryption="true">QUJD</mrng:Connections>"#;
        let e = from_xml(x).unwrap_err().to_string();
        assert!(e.contains("fully encrypted"), "{e}");
    }

    #[test]
    fn mremoteng_csv_export_rebuilds_folders() {
        let csv = "Name;Id;Parent;NodeType;Description;Username;Password;Hostname;Port;Protocol\r\n\
                   Prod;c1;;Container;;;;;0;RDP\r\n\
                   Web;c2;c1;Container;;;;;0;RDP\r\n\
                   web-1;n1;c2;Connection;\"has ; and \"\"quotes\"\"\";deploy;pw1;192.0.2.10;22;SSH2\r\n\
                   dc;n2;c1;Connection;;admin;;192.0.2.20;3389;RDP\r\n";
        let s = from_csv(csv).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].folder.as_str(), s[0].kind, s[0].port), ("Prod/Web", Kind::Ssh, Some(22)));
        assert_eq!(s[1].folder, "Prod");
        assert_eq!(s[0].options["mremoteng"]["Description"], "has ; and \"quotes\"");
        assert!(!serde_json::to_string(&s[0].options).unwrap().contains("pw1"));
    }

    #[test]
    fn plain_csv_matches_columns_by_name() {
        let csv = "\u{feff}host,user,port,folder,notes\nweb.example,deploy,2222,Clients\\Acme,\"line1\nline2\"\n\n10.0.0.5,,,,\n";
        let s = from_csv(csv).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(
            (s[0].name.as_str(), s[0].user.as_deref(), s[0].port, s[0].folder.as_str(), s[0].kind),
            ("web.example", Some("deploy"), Some(2222), "Clients/Acme", Kind::Ssh)
        );
        assert_eq!(s[0].options["csv"]["notes"], "line1\nline2");
        assert_eq!(s[1].host.as_deref(), Some("10.0.0.5"));
        assert!(from_csv("a,b\n1,2\n").unwrap_err().to_string().contains("Name or Host"));
    }
}
