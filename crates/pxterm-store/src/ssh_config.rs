//! `~/.ssh/config` → PXterm sessions (WBS 4.2.3.4), offered as suggestions:
//! the user picks which hosts to add.
//!
//! One session per alias of each `Host` line. Skipped: patterns (`*`, `?`, `!`),
//! git hosts (GitHub, GitLab, Bitbucket, Azure DevOps, or `User git`), and
//! `Match` blocks. `Host *` values fill what a host leaves unset, the first
//! value of a keyword wins, as in OpenSSH. `Include` is not followed.

use serde_json::{Map, Value};

use crate::{Kind, Session};

pub const FOLDER: &str = "SSH config";

const GIT_HOSTS: &[&str] = &["github.com", "gitlab.com", "bitbucket.org", "ssh.dev.azure.com", "vs-ssh.visualstudio.com"];

/// `home` expands `~/` in `IdentityFile`.
pub fn sessions(text: &str, home: &str) -> Vec<Session> {
    // (aliases, keyword → value) per block; keywords lower-cased.
    let mut blocks: Vec<(Vec<String>, Map<String, Value>)> = vec![];
    let mut in_match = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once(|c: char| c == '=' || c.is_whitespace()) {
            Some((k, v)) => (k.to_ascii_lowercase(), v.trim_start_matches(|c: char| c == '=' || c.is_whitespace()).trim()),
            None => continue,
        };
        match key.as_str() {
            "host" => {
                in_match = false;
                blocks.push((value.split_whitespace().map(|a| a.trim_matches('"').to_string()).collect(), Map::new()));
            }
            "match" => in_match = true,
            _ if in_match => {}
            _ => {
                if let Some((_, opts)) = blocks.last_mut() {
                    opts.entry(key).or_insert_with(|| Value::String(value.trim_matches('"').to_string()));
                }
            }
        }
    }

    let defaults: Map<String, Value> = blocks
        .iter()
        .filter(|(aliases, _)| aliases.iter().any(|a| a == "*"))
        .flat_map(|(_, o)| o.clone())
        .collect();

    let mut out = vec![];
    for (aliases, opts) in &blocks {
        let mut opts = opts.clone();
        for (k, v) in &defaults {
            opts.entry(k.clone()).or_insert_with(|| v.clone());
        }
        let get = |k: &str| opts.get(k).and_then(Value::as_str).filter(|v| !v.is_empty());
        for alias in aliases {
            if alias.contains(['*', '?', '!']) {
                continue;
            }
            let host = get("hostname").unwrap_or(alias).replace("%h", alias);
            let git = GIT_HOSTS.iter().any(|g| host.eq_ignore_ascii_case(g) || alias.eq_ignore_ascii_case(g));
            if git || get("user") == Some("git") {
                continue;
            }
            let mut s = Session::new(alias.clone(), Kind::Ssh);
            s.folder = FOLDER.into();
            s.host = Some(host);
            s.port = get("port").and_then(|p| p.parse().ok());
            s.user = get("user").map(String::from);
            s.key_path = get("identityfile").map(|p| match p.strip_prefix("~/") {
                Some(rest) => format!("{}/{rest}", home.trim_end_matches(['/', '\\'])),
                None => p.to_string(),
            });
            s.options.insert("ssh_config".into(), Value::Object(opts.clone()));
            out.push(s);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"
# personal
Host web web-alias
    HostName 192.0.2.10
    User deploy
    Port 2222
    IdentityFile ~/.ssh/id_web
    ProxyJump bastion

Host bastion
  HostName=bastion.example.net

Host github.com gh
    HostName github.com
    User git

Host gitea
    HostName git.example.net
    User git

Host *.internal 10.0.*
    User ops

Match host db exec "true"
    User nobody

Host db
    Port 5022

Host *
    User fallback
    ServerAliveInterval 30
"#;

    #[test]
    fn hosts_become_sessions_patterns_and_git_hosts_skipped() {
        let s = sessions(CONFIG, "C:\\Users\\me");
        let names: Vec<_> = s.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["web", "web-alias", "bastion", "db"]);

        let web = &s[0];
        assert_eq!((web.host.as_deref(), web.port, web.user.as_deref()), (Some("192.0.2.10"), Some(2222), Some("deploy")));
        assert_eq!(web.key_path.as_deref(), Some("C:\\Users\\me/.ssh/id_web"));
        assert_eq!(web.folder, FOLDER);
        assert_eq!(web.options["ssh_config"]["proxyjump"], "bastion");
        assert_eq!(web.options["ssh_config"]["serveraliveinterval"], "30", "Host * fills what is unset");

        assert_eq!(s[2].host.as_deref(), Some("bastion.example.net"), "key=value form");
        assert_eq!(s[2].user.as_deref(), Some("fallback"));
        // The Match block's `User nobody` must not leak into the next Host.
        assert_eq!((s[3].host.as_deref(), s[3].port, s[3].user.as_deref()), (Some("db"), Some(5022), Some("fallback")));
    }

    #[test]
    fn empty_or_host_less_config_gives_nothing() {
        assert!(sessions("", "/home/me").is_empty());
        assert!(sessions("User root\nPort 22\n", "/home/me").is_empty());
    }
}
