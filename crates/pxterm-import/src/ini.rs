//! INI reader for MobaXterm `MobaXterm.ini`, `.mxtsessions` and `.moba` files.
//!
//! These files are Windows-1252 (CP1252) encoded with CRLF line endings.
//! Decoding goes through `encoding_rs`, never UTF-8.

use encoding_rs::WINDOWS_1252;
use std::io;
use std::path::Path;

/// One `[section]` of the INI file, preserving entry order.
#[derive(Debug, Clone)]
pub struct IniSection {
    pub name: String,
    pub entries: Vec<(String, String)>,
}

impl IniSection {
    /// First value for `key`, if present.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// A parsed INI file.
#[derive(Debug, Clone, Default)]
pub struct IniFile {
    pub sections: Vec<IniSection>,
}

/// A `[Bookmarks]` / `[Bookmarks_N]` folder with its raw session lines.
#[derive(Debug, Clone)]
pub struct BookmarkFolder {
    /// Value of `SubRep` (empty for the root "User sessions" folder).
    /// Nested folders use `\` as separator, e.g. `Folder1\Folder2`.
    pub name: String,
    /// `ImgNum` icon number (42 = root folder with person, 41 = plain folder).
    pub icon: i64,
    /// `(session name, raw session line)` pairs, in file order.
    pub lines: Vec<(String, String)>,
}

impl BookmarkFolder {
    /// Display path of the folder; the root folder reads "User sessions".
    pub fn display_path(&self) -> String {
        if self.name.is_empty() {
            "User sessions".to_string()
        } else {
            self.name.clone()
        }
    }
}

impl IniFile {
    /// Load an INI file from disk, decoding CP1252.
    pub fn load(path: &Path) -> io::Result<IniFile> {
        let bytes = std::fs::read(path)?;
        Ok(Self::from_cp1252_bytes(&bytes))
    }

    /// Parse from raw CP1252-encoded bytes.
    pub fn from_cp1252_bytes(bytes: &[u8]) -> IniFile {
        let (text, _, _) = WINDOWS_1252.decode(bytes);
        Self::from_text(&text)
    }

    /// Parse from an already decoded string (LF or CRLF).
    pub fn from_text(text: &str) -> IniFile {
        let mut sections = Vec::new();
        let mut current: Option<IniSection> = None;
        for raw in text.split('\n') {
            let line = raw.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') && line.len() >= 2 {
                if let Some(sec) = current.take() {
                    sections.push(sec);
                }
                current = Some(IniSection {
                    name: line[1..line.len() - 1].to_string(),
                    entries: Vec::new(),
                });
            } else if let Some(eq) = line.find('=')
                && let Some(sec) = current.as_mut() {
                    // Session names may contain '='; the key is everything before
                    // the FIRST '='.
                    sec.entries
                        .push((line[..eq].to_string(), line[eq + 1..].to_string()));
                }
        }
        if let Some(sec) = current {
            sections.push(sec);
        }
        IniFile { sections }
    }

    /// Section by exact name.
    pub fn section(&self, name: &str) -> Option<&IniSection> {
        self.sections.iter().find(|s| s.name == name)
    }

    /// `get("Misc", "SessionP")`-style accessor.
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.section(section).and_then(|s| s.get(key))
    }

    /// Bookmark folders: `[Bookmarks]` first, then `[Bookmarks_N]` ordered by N.
    /// Only entries whose value starts with `#` (real session lines) are kept.
    pub fn bookmark_folders(&self) -> Vec<BookmarkFolder> {
        let mut numbered: Vec<(usize, &IniSection)> = Vec::new();
        for sec in &self.sections {
            if sec.name == "Bookmarks" {
                numbered.push((0, sec));
            } else if let Some(n) = sec
                .name
                .strip_prefix("Bookmarks_")
                .and_then(|s| s.parse::<usize>().ok())
            {
                numbered.push((n, sec));
            }
        }
        numbered.sort_by_key(|(n, _)| *n);
        numbered
            .into_iter()
            .map(|(_, sec)| {
                let name = sec.get("SubRep").unwrap_or("").to_string();
                let icon = sec
                    .get("ImgNum")
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(41);
                let lines = sec
                    .entries
                    .iter()
                    .filter_map(|(k, v)| {
                        if v.starts_with('#') {
                            Some((k.clone(), v.clone()))
                        } else { v.find("=#").map(|idx| (format!("{k}={}", &v[..idx]), v[idx + 1..].to_string())) }
                    })
                    .collect();
                BookmarkFolder { name, icon, lines }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_cp1252_euro_sign() {
        // 0x80 is the Euro sign in CP1252 (invalid in UTF-8).
        let bytes = b"[Bookmarks]\r\nSubRep=\r\nImgNum=42\r\nEuro\x80Host=#109#0%h%22%u#T%10#0# #-1\r\n";
        let ini = IniFile::from_cp1252_bytes(bytes);
        let folders = ini.bookmark_folders();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].lines.len(), 1);
        assert_eq!(folders[0].lines[0].0, "Euro\u{20AC}Host");
    }

    #[test]
    fn bookmark_folders_sorted_and_filtered() {
        let text = "[Bookmarks]\r\nSubRep=\r\nImgNum=42\r\nA=#109#0%h%22%u\r\n\
                    [Bookmarks_2]\r\nSubRep=B\r\nImgNum=41\r\nX=#109#0%h%22%u\r\n\
                    [Bookmarks_1]\r\nSubRep=A\\B\r\nImgNum=41\r\nY=#109#0%h%22%u\r\n";
        let ini = IniFile::from_text(text);
        let folders = ini.bookmark_folders();
        assert_eq!(folders.len(), 3);
        assert_eq!(folders[0].name, "");
        assert_eq!(folders[0].display_path(), "User sessions");
        assert_eq!(folders[1].name, "A\\B");
        assert_eq!(folders[2].name, "B");
    }

    #[test]
    fn session_name_with_equals_sign() {
        let text = "[Bookmarks]\r\nSubRep=\r\nImgNum=42\r\nname=with=eq=#109#0%h%22%u\r\n";
        let ini = IniFile::from_text(text);
        let folders = ini.bookmark_folders();
        assert_eq!(folders[0].lines[0].0, "name=with=eq");
    }
}
