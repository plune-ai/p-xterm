# pxterm-import

PXterm session importers. Currently implemented: **MobaXterm** session/password
import from `MobaXterm.ini`, `.mxtsessions` and `.moba` files.

## What it does

- Reads MobaXterm INI files in their native **Windows-1252 (CP1252)** encoding
  with CRLF line endings (`encoding_rs`, never UTF-8).
- Parses `[Bookmarks]` / `[Bookmarks_N]` folders and the session lines
  (`Name=#<reconnect>#<icon>#<group1>#<group2>#<start>#<comment>#<tab_color>`),
  including MobaXterm escapes (`__PTVIRG__`, `__DBLQUO__`, `__PIPE__`,
  `__PERCENT__`, `__DIEZE__`, `_CurrentDrive_`) and booleans (`-1`/`0`).
- Understands session types **SSH (0), RDP (4), VNC (5), SFTP (7),
  Browser (11)** — host, port, user, keys, proxy, SSH gateway chains
  (`__PIPE__`-lists zipped into per-hop structs), terminal settings, start
  mode, comment and tab color. Unknown types are kept as raw field lists.
- Decrypts `[Passwords]` and `[Credentials]` entries with both MobaXterm
  schemes (see below).
- Exports **JSON** (default, agent-first) or an OpenSSH **ssh config** fragment
  for SSH sessions.

## CLI

```text
pxterm-import mobaxterm <path> [--master-password <pwd>]
    [--format json|sshconfig] [-o <out>]
    [--sys-username <u>] [--sys-hostname <h>]
```

Examples:

```sh
# Everything to JSON on stdout
pxterm-import mobaxterm MobaXterm.ini

# With a master password (AES-256-CFB8 scheme)
pxterm-import mobaxterm MobaXterm.ini --master-password hunter2 -o import.json

# ssh config fragment for the SSH sessions of a shared export
pxterm-import mobaxterm team.mxtsessions --format sshconfig -o mobaxterm.conf

# File written on another machine (nibble cipher is keyed by machine identity)
pxterm-import mobaxterm MobaXterm.ini --sys-username bob --sys-hostname DESKTOP-1
```

## JSON output structure

```jsonc
{
  "sessions": [
    {
      "name": "Reference SSH",
      "folder": "Servers\\Web",        // bookmark SubRep, "" = root
      "type": "ssh",                    // ssh | rdp | vnc | sftp | browser | unknown
      "protocol": "ssh",                // serde tag of the payload below
      "icon": 109,
      "display_reconnect_message": true,
      "start_mode": 0,                  // 0 tab, 1 detached, 2 maximized, 3 fullscreen
      "comment": "…",
      "tab_color": -1,                  // -1 = unset, else decimal RGB
      "terminal": { "font", "font_size", "charset", "foreground", "background",
                    "cursor_color", "cursor_type", "backspace_sends_bs",
                    "log_output", "terminal_type", "lock_terminal_title",
                    "color_scheme", "rows", "columns", "syntax_highlighting",
                    "expert_settings" },
      "host": "192.0.2.10",
      "port": 22,
      "user": "testuser",               // absent when "<default>"
      "private_key": "C:\\keys\\id_rsa",
      "gateways": [ { "host", "port", "user", "private_key" } ],
      "proxy": { "type": "http", "host", "port", "login", "command" },
      // … per-protocol fields (see src/session.rs)
    }
  ],
  "folders": [ { "name": "User sessions", "icon": 42 } ],
  "credentials": [
    {
      "id": "ssh22:user@host",
      "kind": "password",               // or "credential" ([Credentials])
      "user": "user", "host": "host",
      "password": "…",                  // absent on failure
      "error": "…"                      // present on failure
    }
  ]
}
```

## Crypto notes (read-only, for migration)

1. **Nibble cipher** (no master password): 16-char key crafted from
   `sys_username + sys_hostname` and `conn_username + conn_hostname`
   (`[Credentials]`: `SessionP` alone). Each plaintext byte becomes two nibbles
   (LOW then HIGH); each nibble is emitted as the key char at that index and
   the key rotates right by one. Noise chars (base64 alphabet minus key chars)
   are dropped on decryption. Reference: HyperSine/how-does-MobaXterm-encrypt-password.
2. **AES-256-CFB8** (master password): `key = SHA512(master)[0..32]`,
   `IV = AES-256-ECB(key)(0x00×16)` (fixed IV — MobaXterm's known weakness),
   `base64(AES-256-CFB8(key, IV))`. CFB8 is implemented as a small
   shift-register over RustCrypto `aes` (no `cfb-mode` dependency).
   Newer MobaXterm versions prefix such entries with `_@`; these require
   `--master-password` and produce an explicit error otherwise.

PXterm itself will not reuse either scheme — see the phase-1 report.

## Layout

```
src/ini.rs      CP1252 INI reader + bookmark folder extraction
src/session.rs  session model + line parser (+ escaping helpers)
src/crypto.rs   nibble cipher + AES-256-CFB8 + scheme dispatch
src/convert.rs  ImportResult JSON + ssh-config rendering
src/main.rs     CLI (clap)
tests/          integration tests + synthetic .mxtsessions fixture
tests/fixtures/gen_fixtures.py  regenerates reference.mxtsessions (CP1252/CRLF)
```

## Known limitations / notes

- When a custom 16-color palette replaces the `_Std_Colors_N_` token at
  group2 index 16, subsequent group2 indices shift; this layout is not decoded
  yet (expert settings are kept raw).
- The nibble cipher has no integrity check: decrypting with a wrong machine
  identity yields garbage instead of an error. Use `--sys-username/--sys-hostname`
  if the file came from another machine.
- `[Sesspass]` (DPAPI-wrapped master-password hash) and the registry backend
  (`PasswordsInRegistry=1`) are planned (P1): on the owner's machine the
  DPAPI unwrap would allow decrypting `_@` entries without prompting.
- SFTP proxy passwords are stored **plaintext** by MobaXterm and are exported
  as-is (`proxy.password`).
