# PXterm

Cross-platform terminal and remote-session manager for Windows, macOS and Linux,
written in Rust.

## Status

Early development. What exists today:

| Path | What |
|---|---|
| `crates/pxterm-import` | Importer for MobaXterm sessions (`MobaXterm.ini`, `.mxtsessions`), including stored-password decryption. CLI + library, JSON and `ssh_config` output. |
| `crates/pxterm-ssh`, `pxterm-secrets`, `pxterm-store` | SSH core (russh, known_hosts, agent, PuTTY `.ppk` keys as they are), OS keychain with an optional master password (Argon2id + AES-256-GCM), saved sessions file with PuTTY, mRemoteNG, CSV and `~/.ssh/config` import. |
| `app/` | Desktop app: Tauri 2 + Svelte 5 + xterm.js. SSH tabs, SFTP panel, saved sessions, import from MobaXterm, mRemoteNG, CSV, PuTTY and `~/.ssh/config`, MultiExec. UI notes: [docs/ui.md](docs/ui.md). |
| `tools/test-sshd/` | Disposable OpenSSH server in Docker for local and CI tests. |

## Build

```sh
cargo test --workspace --exclude pxterm-app     # core crates
cd app && npm ci && npm run tauri dev            # desktop app
```

## Security

To report a vulnerability, see [SECURITY.md](SECURITY.md).

## License

[Apache-2.0](LICENSE)
