# PXterm sessions file, format v1

One JSON file per user, `sessions.json` in the app config folder. Read and written by `crates/pxterm-store`.

```json
{
  "version": 1,
  "sessions": [
    {
      "id": "18a3f0c2b5d4e000-0",
      "name": "web-1",
      "folder": "Servers/Web",
      "kind": "ssh",
      "host": "192.0.2.10",
      "port": 22,
      "user": "deploy",
      "key_path": "C:\\keys\\id_ed25519",
      "tags": ["prod"],
      "pinned": true,
      "options": { "mobaxterm": { "...": "the original import record" } },
      "created": 1733356800,
      "modified": 1733356800,
      "last_used": 1733400000
    }
  ]
}
```

| Field | Meaning |
|---|---|
| `version` | Format version. A file with a higher version than the app reads is refused, never rewritten. |
| `id` | Unique in the file. Kept across renames and moves. |
| `folder` | Path with `/` between segments; empty means the root. |
| `kind` | `ssh`, `sftp`, `telnet`, `serial`, `rdp`, `vnc`, `shell`, `browser`, `other`. |
| `host`, `port`, `user`, `key_path` | Connection basics. `key_path` is a path, never the key. |
| `tags`, `pinned` | Sidebar filtering and pinning. |
| `options` | Protocol settings. `options.mobaxterm`, `options.putty`, `options.mremoteng`, `options.csv` or `options.ssh_config` keeps the whole imported record, so nothing from the source is lost. |
| `created`, `modified`, `last_used` | Unix seconds. `last_used` feeds «Recent». |

## Rules

- **No secrets in this file.** Passwords and key passphrases are in the OS credential store (`crates/pxterm-secrets`), service `PXterm`, account `user@host:port#password` or `#passphrase`. Fields whose name ends in `password` (`Password`, `ProxyPassword`, `RDGatewayPassword` …) are removed from imported records.
- **Master password (optional).** Turned on in Settings, it seals every secret PXterm keeps in the OS store: the stored value becomes `pxmp1:` + base64(12-byte nonce ‖ AES-256-GCM ciphertext), the key derived with Argon2id (64 MiB, 3 passes, 1 lane) from the master password. `master.json` next to `sessions.json` holds the salt, the Argon2 cost and a sealed check value, never the password. The key is only in memory: it is dropped by «Lock now» and, on Windows, when the computer is locked; PXterm asks again on unlock or when a saved password is needed. Policy: at least 8 characters from 3 of 4 classes (lower case, upper case, digits, symbols). Turning it off needs the password and stores the secrets plain again. `PXTERM_KEYCHAIN_SERVICE` replaces the service name `PXterm` (tests use it).
- **Atomic writes.** The new content goes to `sessions.json.tmp`, is flushed to disk, then renamed over `sessions.json`. A crash leaves either the old or the new file, never half of one.
- **One writer.** An open store holds an exclusive lock on `sessions.json.lock`. A second PXterm window gets «the sessions file is open in another PXterm window» instead of overwriting.
- **A damaged file is kept.** It is reported and left as it is; nothing is written over it.
- **Import is idempotent.** A session whose folder and name already exist is skipped.

## MobaXterm session types

Type numbers are the first field of a MobaXterm session line.

| MobaXterm (type) | PXterm `kind` | Opens in PXterm today |
|---|---|---|
| SSH (0) | `ssh` | yes |
| Telnet (1) | `other` until the telnet importer lands → `telnet` | no (WBS 5.3.1) |
| Rsh (2) | `other` | no |
| Xdmcp (3) | `other` | no |
| RDP (4) | `rdp` | no (WBS 5.1) |
| VNC (5) | `vnc` | no (WBS 5.2) |
| FTP (6) | `other` | no |
| SFTP (7) | `sftp` | yes, as an SSH connection with the SFTP panel |
| Serial (8) | `other` until the serial importer lands → `serial` | no (WBS 5.3.2) |
| File (9) | `other` | no |
| Shell (10) | `other` → `shell` | no (WBS 6.1) |
| Browser (11) | `browser` | no |
| Mosh (12) | `other` | no |
| AWS S3 (13) | `other` | no |
| WSL (14) | `other` → `shell` | no (WBS 6.1.2) |

Numbers 0, 4, 5, 7 and 11 are confirmed by the format description the importer is built from and by real files. The others are inferred: they follow the order of the session types in that description, which the confirmed five match exactly. Check them against a real file before relying on them. The importer parses types 0, 4, 5, 7 and 11 today and keeps every other line as raw fields.

## Other importers

One import button reads them all; the format follows the file extension.

| Source | How | Folder | `kind` from |
|---|---|---|---|
| PuTTY | type `putty` instead of a path; reads `HKCU\Software\SimonTatham\PuTTY\Sessions` (Windows only). `Default Settings` is skipped, `%XX` in names decoded, `user@host` in `HostName` split. | `PuTTY` | `Protocol`: `ssh`, `telnet`, `serial` (host = `SerialLine`); `rlogin`, `raw` → `other` |
| mRemoteNG | `confCons.xml`. A fully encrypted file is refused with a hint to save it unencrypted or export CSV; per-field encrypted passwords are dropped. | the `Container` nodes | `Protocol`: `SSH1`/`SSH2` → `ssh`, `Telnet`, `RDP`, `VNC`, `HTTP`/`HTTPS` → `browser`, the rest → `other` |
| mRemoteNG CSV export | `.csv` with `;`, `Id`, `Parent`, `NodeType` columns. | rebuilt from `Parent` | as above |
| `~/.ssh/config` | type `ssh` instead of a path; a dialog lists the hosts, new ones ticked, saved ones greyed. One session per alias of each `Host`; patterns (`*`, `?`, `!`), git hosts (GitHub, GitLab, Bitbucket, Azure DevOps, `User git`) and `Match` blocks are left out; `Host *` fills unset values; `Include` is not followed; `~/` in `IdentityFile` expands. All keywords kept in `options.ssh_config`. `PXTERM_SSH_CONFIG` replaces the path (tests). | `SSH config` | always `ssh` |
| Plain CSV | `.csv` with `,` or `;` and a header row. Columns by name, any case: `Name`, `Host`/`Hostname`/`Address`, `Port`, `User`/`Username`, `Protocol` (default `ssh`), `Folder` (`/` or `\`). A row needs a name or a host. | `Folder` | `Protocol` |

PuTTY `.ppk` keys (v2 and v3, with or without a passphrase) are used as they are: `key_path` may point to one, no conversion.
