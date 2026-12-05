# PXterm requirements — Phase 4: SSH core to production state

Source: the project WBS, phase 4 (P0). One requirement per sub-task; the acceptance
criteria are the sub-task's acceptance check. Imported into Plune with
`plune requirements import`; links to cases are in `traceability.md`.
The Plune project holds the same list: after a change here, import again
(a dry run until `--yes`) so the two stay equal.

## Requirements

| ID | Requirement | Priority | Category | Status | Acceptance criteria |
|----|-------------|----------|----------|--------|---------------------|
| WBS-4.1.1.1 | A reproducible test SSH host runs on localhost:2222 | P0 | Functional | done | `bash tools/test-sshd/up.sh` starts it; `ssh -p 2222 tester@127.0.0.1` works with the password and with the generated keys |
| WBS-4.1.1.2 | Password login: a shell with clean output, resize and a clean close | P0 | Functional | done | echo and `ls -la` print without artifacts; resizing keeps the session; closing the tab disconnects cleanly |
| WBS-4.1.1.3 | Key login with ed25519 and RSA keys | P0 | Functional | done | Both key types log in through the UI |
| WBS-4.1.1.4 | Failed connections show a readable error | P0 | Functional | done | Wrong password, unreachable host and closed port each show a readable message, never a silent failure |
| WBS-4.1.2.1 | Host keys are kept in an OpenSSH-compatible known_hosts | P0 | Functional | done | SHA256 fingerprints; read, write and remove are unit-tested; survives a restart |
| WBS-4.1.2.2 | The server key is checked against known_hosts | P0 | Functional | done | Known key connects; unknown and changed keys stop the connection with their own error |
| WBS-4.1.2.3 | Trust dialogs for a new and a changed host key | P0 | Functional | done | A new host shows its fingerprint to accept; a changed key blocks and is replaced only on confirmation; a trusted host reconnects without a dialog |
| WBS-4.1.3.1 | Keepalive every 60 s | P0 | Functional | done | A session lives through an idle NAT period over 10 minutes |
| WBS-4.1.3.2 | A dropped connection reconnects and keeps the scrollback | P0 | Functional | done | Restarting the server makes the tab reconnect; earlier output stays; a changed host key stops the reconnect |
| WBS-4.1.3.3 | Connection timeout setting | P0 | Functional | done | The SSH form has a timeout, 10 s by default |
| WBS-4.1.4.1 | SSH agent login (OpenSSH agent, Pageant) | P0 | Functional | done | A key from the agent logs in without a passphrase form; no agent gives a readable error |
| WBS-4.1.4.2 | Passwords and passphrases live in the OS keychain | P0 | Non-functional | done | No secret is stored in PXterm's own files; a secret is saved only after a successful login |
| WBS-4.1.4.3 | Remember and forget a saved password | P0 | Functional | done | After a restart the session connects without typing; Forget removes it |
| WBS-4.2.1.1 | A versioned sessions file format | P0 | Functional | done | `docs/session-format.md` maps all MobaXterm session types |
| WBS-4.2.1.2 | Sessions are stored atomically by one writer | P0 | Non-functional | done | CRUD unit tests; crash-safe write; a second window cannot overwrite the file |
| WBS-4.2.1.3 | MobaXterm import lands in saved sessions with its folders | P0 | Functional | done | After importing the reference file every session is in the tree; a second import adds nothing |
| WBS-4.2.2.1 | Credentials are linked to sessions through the keychain | P0 | Functional | done | Imported SSH passwords can be saved to the keychain, never to the file |
| WBS-4.2.2.2 | Optional master password | P0 | Non-functional | done | Without it everything works through the OS keychain; with it the saved secrets are also encrypted (Argon2id, AES-256-GCM); weak passwords are refused |
| WBS-4.2.2.3 | The master password is asked again after the OS session is locked | P0 | Non-functional | done | Locking Windows drops the key; unlocking asks for it; only when the master password is on |
| WBS-4.2.3.1 | Import PuTTY sessions from the Windows registry | P0 | Functional | done | PuTTY sessions appear in the tree with host, port and protocol |
| WBS-4.2.3.2 | Import mRemoteNG XML and CSV | P0 | Functional | done | Test files become sessions without losing fields |
| WBS-4.2.3.3 | PuTTY .ppk keys work | P0 | Functional | done | A .ppk key (v2, v3, with a passphrase) connects |
| WBS-4.2.3.4 | Import hosts from ~/.ssh/config as suggestions | P0 | Functional | done | The config's aliases appear in the tree; patterns and git hosts are left out |
| WBS-4.2.4.1 | Session tree: folders, drag and drop, rename, duplicate, delete with undo | P0 | Functional | done | Every change reaches the sessions file |
| WBS-4.2.4.2 | Session search, Recent and Pinned | P0 | Non-functional | done | With 200+ sessions the filter answers in under 50 ms |
| WBS-4.3.1.1 | SFTP transfer progress and cancel | P0 | Functional | active | A 100 MB file transfers with progress; cancel leaves a consistent state |
| WBS-4.3.1.2 | SFTP transfer queue | P0 | Functional | active | At most 3 transfers run at once; the queue is shown at the bottom |
| WBS-4.3.2.1 | Fall back to SCP when the host has no SFTP subsystem | P0 | Functional | active | A channel failure on the subsystem switches the panel to SCP |
| WBS-4.3.2.2 | Minimal SCP client | P0 | Functional | active | A host without sftp-server: the panel lists, downloads and uploads |
| WBS-4.3.3.1 | Track the terminal's current directory | P0 | Functional | active | The method does not disturb the shell |
| WBS-4.3.3.2 | The SFTP panel follows the terminal | P0 | Functional | active | `cd /var/log` in the terminal switches the panel within 2 s |
| WBS-4.3.4.1 | SFTP rename, delete, mkdir, chmod | P0 | Functional | active | Each works through the SFTP protocol with a confirmation where it destroys data |
| WBS-4.3.4.2 | Drag and drop between the OS and the SFTP panel | P0 | Functional | active | From the OS to the panel uploads; from the panel to the desktop downloads |
| WBS-4.4.1.1 | Search the terminal buffer | P0 | Functional | active | Ctrl+F finds text in a 10 000-line scrollback |
| WBS-4.4.1.2 | Multi-line paste asks first | P0 | Non-functional | active | A multi-line paste shows a confirmation; bracketed paste can be turned off; protects from pastejacking |
| WBS-4.4.1.3 | Links in the terminal | P0 | Functional | active | OSC 8 links and http/https URLs open with Ctrl+Click |
| WBS-4.4.2.1 | Terminal themes and a 16-colour palette per session | P0 | Functional | active | Dark, light and other themes; a custom palette is saved with the session |
| WBS-4.4.2.2 | Terminal font settings | P0 | Functional | active | A system monospace font, its size; ligatures off by default |
| WBS-4.4.3.1 | Save the session output as raw and as HTML | P0 | Functional | active | Raw log of the whole stream and an HTML log with colours, with a file name template |
| WBS-4.4.3.2 | Automatic session log | P0 | Functional | active | The log replays the session byte for byte |
| WBS-4.4.3.3 | Secrets are masked in logs, sharing and buffer views | P0 | Non-functional | active | Known token prefixes (sk-ant-, github_pat_, glpat-, hf_, etc.) and secret keys (password, api_key, authorization, etc.) are masked |
