# PXterm

Cross-platform terminal and remote-session manager for Windows, macOS and Linux,
written in Rust.

## Status

Early development. What exists today:

| Path | What |
|---|---|
| `crates/pxterm-import` | Importer for MobaXterm sessions (`MobaXterm.ini`, `.mxtsessions`), including stored-password decryption. CLI + library, JSON and `ssh_config` output. |
| `poc/` | Proof of concept: Tauri 2 + xterm.js + russh — SSH tabs, SFTP panel, MobaXterm import, broadcast input. |
| `tools/test-sshd/` | Disposable OpenSSH server in Docker for local and CI tests. |

## Build

```sh
cargo test --workspace --exclude pxterm-poc     # core crates
cd poc && npm ci && npm run tauri dev            # desktop POC
```

## Security

To report a vulnerability, see [SECURITY.md](SECURITY.md).

## License

[Apache-2.0](LICENSE)
