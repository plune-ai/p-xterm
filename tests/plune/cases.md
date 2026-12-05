<!-- test
id: 78332c69-bddc-4d38-ac4a-f86142367a97
updatedAt: 2026-12-04T22:55:16.890Z
type: manual
priority: normal
state: active
-->
## a wrong password is never saved in the keychain

## Steps

* Forget the saved password for tester on 127.0.0.1:2222
* Connect with password wrong and Remember checked
* Connect again with an empty password field

## Expected result

The first connect fails with an authentication error; the second asks for a password: nothing was saved.

<!-- test
id: 24ea4a58-0c97-4c34-9b4a-94c0887d667c
updatedAt: 2026-12-04T22:56:34.250Z
type: manual
priority: normal
state: active
-->
## an unknown MobaXterm session type is kept, not dropped

## Steps

* Import a .mxtsessions file with a Serial (type 8) and a Telnet (type 1) session next to SSH sessions

## Expected result

All sessions appear in the result; the unsupported ones are typed unknown with their raw fields kept, and no error stops the import.

<!-- test
id: 52972823-1bae-4ec5-93be-0f7e08d4d078
updatedAt: 2026-12-04T22:57:01.502Z
type: manual
priority: normal
state: active
-->
## reconnect never trusts a changed host key

## Steps

* Connect to the test host and trust its key
* Recreate the server with new host keys while the tab is open (docker rm -f, docker rmi, up.sh)
* Wait for the tab to try to reconnect

## Expected result

Every reconnect attempt is refused with the host-key-changed error; no trust dialog is shown during the reconnect; the tab ends as disconnected and known_hosts still holds the old key.

<!-- suite
id: bb0e5142-8c8d-470c-a7f5-d654fb980b3b
updatedAt: 2026-12-04T21:41:16.683Z
-->
# PXterm > Import > MobaXterm

Import of MobaXterm sessions and stored credentials (`crates/pxterm-import`). Fixture: `crates/pxterm-import/tests/fixtures/reference.mxtsessions` (synthetic hosts, CP1252 + CRLF).

<!-- test
id: 22763c35-3945-463e-bdff-09dfe0273a92
updatedAt: 2026-12-04T22:54:30.224Z
type: automated
priority: high
state: active
spec: crates/pxterm-import/tests/integration.rs:40
-->
## bookmark folders keep their hierarchy @import @mobaxterm

Folders from `[Bookmarks_N]` `SubRep=` become nested folders in the import result.

<!-- test
id: d415d798-f6c8-47fd-8ca0-5e623d1b94ff
updatedAt: 2026-12-04T22:54:30.520Z
type: automated
priority: critical
state: active
spec: crates/pxterm-import/tests/integration.rs:51
-->
## all five reference session types parse @import @mobaxterm @smoke

SSH, RDP, VNC, SFTP and Browser lines of the reference fixture parse into typed sessions with host, port, user, keys, gateways and proxy.

<!-- test
id: fa9261b3-4d7f-4163-94db-f9c02bfa848d
updatedAt: 2026-12-04T22:54:30.753Z
type: automated
priority: normal
state: active
spec: crates/pxterm-import/tests/integration.rs:111
-->
## ssh_config export of SSH sessions @import @sshconfig

<!-- test
id: d8fa6f3c-eb66-470e-998b-aab7e554a3ca
updatedAt: 2026-12-04T22:54:30.962Z
type: automated
priority: high
state: active
spec: crates/pxterm-import/tests/integration.rs:145
-->
## stored passwords decrypt with the machine-keyed scheme @import @credentials @security

<!-- test
id: 1d1cb3a6-1ce2-4dee-abcb-1c24e40fd84b
updatedAt: 2026-12-04T23:11:58.611Z
type: automated
priority: high
state: active
spec: poc/e2e/smoke.mjs
-->
## import a real MobaXterm.ini through the POC sidebar @import @poc

## Preconditions

The reference fixture `crates/pxterm-import/tests/fixtures/reference.mxtsessions` (five sessions in nested folders). PXterm POC running with an empty config folder. Automated in `poc/e2e/smoke.mjs`.

<!-- suite
id: eaad4641-a146-4605-b988-c44306e624db
updatedAt: 2026-12-05T16:31:03.538Z
-->
# PXterm > Import > Other sources

Import from PuTTY, mRemoteNG and CSV into `sessions.json` (`crates/pxterm-store`, WBS 4.2.3), and PuTTY `.ppk` keys. Formats: `docs/session-format.md`. Fixtures: `app/e2e/fixtures/`.

<!-- test
id: 98fafd6a-1a02-432e-9677-1622a481eca7
updatedAt: 2026-12-05T16:31:03.538Z
type: automated
priority: high
state: draft
spec: app/e2e/smoke.mjs
-->
## import an mRemoteNG confCons.xml through the sidebar @import @mremoteng

Import button, path `app/e2e/fixtures/confCons.xml`: only the path is asked (no master password, no keychain question). Two sessions land with folders `mR Prod/mR Web` and `mR Prod`, kinds ssh and rdp, user, host and port kept; the original record is in `options.mremoteng` without passwords. A second import adds nothing.

<!-- test
id: b456ff60-4dfc-4700-a4eb-f97f6dd2aa82
updatedAt: 2026-12-05T16:31:03.538Z
type: automated
priority: normal
state: draft
spec: app/e2e/smoke.mjs
-->
## import a CSV sessions file through the sidebar @import @csv

A plain CSV with a header row (`name,host,user,port,folder`): two SSH sessions in folder `CSV Imports` with user, host and port. mRemoteNG's own `;` CSV export with `Id`/`Parent`/`NodeType` rebuilds its folders (unit test in `crates/pxterm-store/src/mremoteng.rs`).

<!-- test
id: 48602f3a-8850-43bc-baee-f8b1216dcf4d
updatedAt: 2026-12-05T16:31:03.538Z
type: automated
priority: normal
state: draft
spec: app/e2e/smoke.mjs
-->
## import PuTTY sessions from the Windows registry @import @putty

Typing `putty` instead of a path reads `HKCU\Software\SimonTatham\PuTTY\Sessions` into the `PuTTY` folder; `Default Settings` is skipped and `%20` in names decoded. The e2e checks the command answers on any machine; the registry read itself is covered by `crates/pxterm-store/src/putty.rs` on a throwaway key.

<!-- test
id: 7eaa47f4-42c6-44f6-8228-1741701aa78e
updatedAt: 2026-12-05T16:31:03.538Z
type: automated
priority: high
state: draft
spec: crates/pxterm-ssh/tests/live_sshd.rs
-->
## connect with a PuTTY .ppk key @ssh @auth @putty

PPK v3 (ed25519), PPK v3 with a passphrase and PPK v2 (RSA) log in to the test sshd as they are, without conversion. Keys come from `tools/test-sshd/up.sh`.

<!-- test
id: 3dda4dd6-645a-4258-8320-224708cc232f
updatedAt: 2026-12-05T18:24:49.009Z
type: automated
priority: normal
state: draft
spec: app/e2e/smoke.mjs
-->
## import hosts from ~/.ssh/config with suggestions @import @sshconfig

Import button, type `ssh`: a dialog lists the hosts of the config (fixture `app/e2e/fixtures/ssh_config` via `PXTERM_SSH_CONFIG`); patterns and `github.com` are not offered. Unticking one host adds only the other, into folder `SSH config` with user, host and port. Opened again, the saved host is greyed and unticked.

<!-- suite
id: 027d2899-570f-415d-afbe-d428ae004a2d
updatedAt: 2026-12-04T21:41:16.683Z
-->
# PXterm > SSH > Connection

SSH terminal tab in the POC against the test host from `tools/test-sshd` (`bash tools/test-sshd/up.sh`, 127.0.0.1:2222, user `tester`).

<!-- test
id: 4716edd7-cb68-4565-b06e-f896c6a7f9f9
updatedAt: 2026-12-04T22:54:23.904Z
type: manual
priority: critical
state: active
-->
## connect with a password and run commands @ssh @smoke

## Preconditions

Test sshd running. PXterm POC running.

## Steps

* Connect to 127.0.0.1:2222 as `tester` with password `tester-pass`
  *Expected*: a new tab opens with the remote prompt within 3 s
* Type `echo hello` and Enter
  *Expected*: `hello` is printed once, no doubled characters
* Run `ls -la /etc`
  *Expected*: the listing scrolls without broken lines or stray escape codes

<!-- test
id: e87465da-1f72-4596-98ff-a52db00feab0
updatedAt: 2026-12-04T22:54:31.444Z
type: manual
priority: critical
state: active
-->
## connect with an ed25519 key @ssh @auth

## Preconditions

Test sshd running; key `tools/test-sshd/keys/id_ed25519`.

## Steps

* Connect as `tester` with the ed25519 private key and no password
  *Expected*: the remote prompt appears; no password prompt

<!-- test
id: 3fb52e96-4b98-4815-a01a-c0d8ce1fa37f
updatedAt: 2026-12-04T22:54:31.704Z
type: manual
priority: high
state: active
-->
## connect with an RSA PEM key @ssh @auth

## Preconditions

Test sshd running; key `tools/test-sshd/keys/id_rsa` (PEM).

## Steps

* Connect as `tester` with the RSA private key
  *Expected*: the remote prompt appears; no password prompt

<!-- test
id: cd215232-3534-48d3-8aa1-6926840f1742
updatedAt: 2026-12-04T22:54:31.967Z
type: manual
priority: high
state: active
-->
## resize the window during a session @ssh @terminal

## Steps

* Connect, then run `top`
  *Expected*: top fills the tab
* Resize the window smaller and larger
  *Expected*: top redraws to the new size; the session does not drop
* Run `stty size`
  *Expected*: rows and columns match the visible tab

<!-- test
id: 292b68f2-ecbc-4b2c-bde9-5f2199db1154
updatedAt: 2026-12-04T22:54:32.224Z
type: manual
priority: high
state: active
-->
## close the tab disconnects cleanly @ssh

## Steps

* Connect, then close the tab
  *Expected*: the tab disappears, the status bar count drops by one
* On the host, run `who` from another session
  *Expected*: the closed session is gone

<!-- test
id: fa303e45-67a0-48b4-b231-800e66618791
updatedAt: 2026-12-04T22:54:32.449Z
type: manual
priority: high
state: active
-->
## remote exit closes the session @ssh

## Steps

* Connect, then type `exit`
  *Expected*: the tab shows that the session ended; typing does nothing; no error dialog

<!-- test
id: d3f94426-ee11-4cf2-a859-03b2ceefc3ce
updatedAt: 2026-12-04T22:54:32.691Z
type: manual
priority: high
state: active
-->
## wrong password shows a readable error @ssh @negative

## Steps

* Connect as `tester` with password `wrong`
  *Expected*: an authentication error is shown in the UI; no silent hang, no crash

<!-- test
id: 5a65866e-cbe1-4b1e-8799-067b13e4e46a
updatedAt: 2026-12-04T22:54:32.944Z
type: manual
priority: normal
state: active
-->
## unreachable host and closed port fail fast @ssh @negative

## Steps

* Connect to 192.0.2.1:22 (TEST-NET, unroutable)
  *Expected*: a timeout error within the connect timeout, the UI stays responsive
* Connect to 127.0.0.1:2299 (nothing listening)
  *Expected*: «connection refused» error at once

<!-- test
id: c49d6e6a-6ecf-43c7-91bf-3b4b313109e2
updatedAt: 2026-12-04T22:54:33.232Z
type: manual
priority: high
state: active
-->
## connection drop reconnects and keeps the scrollback @ssh @reconnect

WBS 4.1.3: keepalive every 60 s; a connection that drops without an exit status is reopened with the same credentials (3 attempts: 1 s, 2 s, 4 s). A changed host key stops the reconnect instead of being trusted.

## Steps

* Connect to the test host and run `echo before`
  *Expected*: `before` is printed
* Restart the server (`docker restart pxterm-test-sshd`)
  *Expected*: the tab shows «connection lost, reconnecting», then «reconnected»; `before` is still in the scrollback
* Run `echo after`
  *Expected*: `after` is printed in the same tab
* Type `exit`
  *Expected*: «disconnected, exit code 0»; no reconnect attempt

<!-- test
id: 86291f9a-1443-409b-8725-52940fe85fb0
updatedAt: 2026-12-04T22:54:33.506Z
type: manual
priority: high
state: active
-->
## remembered password connects without typing it @ssh @keychain @security

WBS 4.1.4: the password is kept in the OS credential store (Windows Credential Manager, macOS Keychain, Secret Service), only after a successful login.

## Steps

* Connect with the password and «Remember password in the system keychain» checked
  *Expected*: the session opens; the OS credential store has an entry for service `PXterm`, account `tester@127.0.0.1:2222#password`
* Close the tab and connect again with an empty password field
  *Expected*: the session opens without asking for the password
* Press «Forget saved password» and connect with an empty password field
  *Expected*: «enter a password, pick a key, or use the SSH agent»; the store entry is gone
* Connect with a wrong password and «Remember» checked
  *Expected*: authentication fails and nothing is saved

<!-- test
id: 0a27f7af-e42f-4221-a206-53ea63e2fb45
updatedAt: 2026-12-04T22:54:33.768Z
type: manual
priority: high
state: active
-->
## SSH agent login @ssh @auth @agent

## Preconditions

A running agent with the test key: `ssh-agent` + `ssh-add` (Linux/macOS), the OpenSSH Authentication Agent service or Pageant (Windows).

## Steps

* Connect with «Use SSH agent» checked and no password
  *Expected*: the session opens with the key from the agent
* Stop the agent and connect the same way
  *Expected*: «SSH agent: no SSH agent is running …», no crash

<!-- suite
id: 7db2b636-6ba2-44a3-9445-a1b04b12ef52
updatedAt: 2026-12-04T22:36:52.207Z
-->
# PXterm > SSH > Host keys

Trust of server host keys (WBS 4.1.2): an unknown key needs the user's confirmation of its SHA256 fingerprint, a changed key is refused until the user replaces it.

<!-- test
id: e4f9b935-e8da-4e53-ac0e-6b6c879c70a2
updatedAt: 2026-12-04T22:54:34.001Z
type: manual
priority: critical
state: active
-->
## first connection asks to trust the host key @ssh @security @known_hosts

## Preconditions

Empty PXterm known_hosts. Test sshd running.

## Steps

* Connect to 127.0.0.1:2222
  *Expected*: a dialog shows the key algorithm and SHA256 fingerprint before any password is sent
* Compare with `ssh-keygen -lf` of the server key and accept
  *Expected*: fingerprints match; the session opens
* Disconnect and connect again
  *Expected*: no dialog this time

<!-- test
id: f0a07759-db84-4615-a0fc-cace63b6c383
updatedAt: 2026-12-04T22:54:34.248Z
type: manual
priority: critical
state: active
-->
## changed host key blocks the connection @ssh @security @known_hosts

## Preconditions

The test host is already trusted.

## Steps

* Recreate the container so it gets new host keys (`bash tools/test-sshd/up.sh` after `docker rmi pxterm-test-sshd`)
  *Expected*: nothing else changes on the client
* Connect again
  *Expected*: a red warning that the key changed; the connection is refused and no credentials are sent
* Choose to replace the stored key and confirm
  *Expected*: the session opens; next connect has no warning

<!-- test
id: a65be940-00f5-42f3-aada-9d4774ac7ba3
updatedAt: 2026-12-04T22:54:34.519Z
type: manual
priority: high
state: active
-->
## declining the trust dialog does not connect @ssh @security @known_hosts

## Preconditions

Empty PXterm known_hosts. Test sshd running.

## Steps

* Connect to 127.0.0.1:2222 and press Cancel in the trust dialog
  *Expected*: the tab says the connection failed; no password was sent; nothing is added to known_hosts

<!-- suite
id: dcebd081-be9b-4022-887c-d19634a08095
updatedAt: 2026-12-04T21:41:16.683Z
-->
# PXterm > SFTP panel

SFTP over the same SSH connection.

<!-- test
id: 784d9dd6-040f-4783-9aa7-07d3107cf92f
updatedAt: 2026-12-04T22:50:48.205Z
type: manual
priority: high
state: active
-->
## list and navigate directories @sftp @smoke

## Steps

* Connect to the test host and open the SFTP panel
  *Expected*: the listing of the start directory with names, sizes, dates
* Double-click `/etc`
  *Expected*: the panel shows `/etc`; going up returns to the parent

<!-- test
id: a8883e57-0220-4c7b-9444-22b9af3cfd0d
updatedAt: 2026-12-04T22:51:59.535Z
type: manual
priority: high
state: active
-->
## download and upload a file @sftp

## Steps

* Download `/etc/os-release` to a local folder
  *Expected*: the local file matches the remote one byte for byte
* Upload a local 1 MB file to `/home/tester`
  *Expected*: `ls -l` in the terminal shows it with the same size

<!-- test
id: 42d19b94-8ad1-463d-89ab-6888d2529400
updatedAt: 2026-12-04T22:54:34.780Z
type: manual
priority: critical
state: active
-->
## SFTP traffic never shows up in the terminal @sftp @terminal @regression

Regression of 04.12.2026: the SFTP channel shares the SSH connection, and its binary protocol bytes were printed in the terminal tab; closing the SFTP channel also ended the terminal session.

## Steps

* Connect, open the SFTP panel and list `/` and `/usr` several times
  *Expected*: the terminal shows nothing new; no binary garbage
* Type `echo still-here` in the terminal
  *Expected*: the session is alive and prints `still-here`

<!-- suite
id: 009f1991-96dd-4282-b1f4-5153b1f1b855
updatedAt: 2026-12-04T21:41:16.683Z
-->
# PXterm > Tabs and broadcast

<!-- test
id: c86606df-1fac-432d-a069-5c4a34a4ac35
updatedAt: 2026-12-05T12:08:58.142Z
type: manual
priority: normal
state: active
-->
## broadcast input goes to every open tab @terminal @broadcast

## Steps

* Open two SSH tabs to the test host and enable Broadcast
  *Expected*: a red broadcast indicator in the status bar
* Type `echo both` in one tab
  *Expected*: both tabs show `echo both` and its output once
* Disable Broadcast and type in one tab
  *Expected*: only that tab receives input

<!-- suite
id: 056c917c-9197-4a39-b129-ec71c143e581
updatedAt: 2026-12-05T12:08:58.073Z
-->
# PXterm > Sessions > Tree

Operations on saved sessions in the sidebar (WBS 4.2.4). The tree starts from the five sessions of `crates/pxterm-import/tests/fixtures/reference.mxtsessions`; every change must reach `sessions.json` in the config folder. Automated in `app/e2e/smoke.mjs`.

<!-- test
id: 317c0663-bb05-494c-ad6f-ea4ab811fa98
updatedAt: 2026-12-05T12:08:58.226Z
type: automated
priority: high
state: draft
spec: app/e2e/smoke.mjs
-->
## rename a saved session in the tree @sessions @tree

Right-click a session, choose Rename, type a new name and press Enter: the row shows the new name and `sessions.json` holds it.

<!-- test
id: 786c59d1-33b5-4069-8c57-74863cc0aa77
updatedAt: 2026-12-05T12:08:58.268Z
type: automated
priority: high
state: draft
spec: app/e2e/smoke.mjs
-->
## delete a saved session and undo it @sessions @tree

Duplicate a session, select the copy and press Delete: the row and its entry in `sessions.json` are gone and a «Deleted» bar with Undo shows for 10 s. Undo brings the copy back in the tree and in `sessions.json`.

<!-- test
id: a83f38e2-0756-48bb-b77a-2a1283e17338
updatedAt: 2026-12-05T12:08:58.301Z
type: automated
priority: normal
state: draft
spec: app/e2e/smoke.mjs
-->
## pin a session to the top of the tree @sessions @tree

Context menu → Pin: a Pinned group appears at the top with that session, and its row in the folder shows a star.

<!-- test
id: ad24219c-b094-4d07-af67-2f69b1cdc5b1
updatedAt: 2026-12-05T12:08:58.333Z
type: automated
priority: normal
state: draft
spec: app/e2e/smoke.mjs
-->
## search filters the session tree @sessions @tree @search

The search button opens a filter; `sftp` leaves only the matching session with its folders open. Escape closes the search and the full tree is back.

<!-- test
id: 791887ef-ef33-4e46-8d12-e07ac7f33ad7
updatedAt: 2026-12-05T12:08:58.364Z
type: automated
priority: normal
state: draft
spec: app/e2e/smoke.mjs
-->
## drag a session into a folder @sessions @tree

Drag a row onto another folder's header: the header is highlighted, the rows do not shift under the pointer, and after release the session sits in that folder in the tree and in `sessions.json`.

<!-- suite
id: b284687a-3ad4-4a6c-994c-d04867c20a9a
updatedAt: 2026-12-05T16:57:00.308Z
-->
# PXterm > Security > Master password

Optional master password over the OS keychain (WBS 4.2.2.2–4.2.2.3). The e2e writes secrets to the `PXterm-e2e` keychain service (`PXTERM_KEYCHAIN_SERVICE`), never the user's own. Crypto and policy unit tests: `crates/pxterm-secrets/src/master.rs`.

<!-- test
id: f7596ee6-da1a-4115-a6ba-9e65030c2910
updatedAt: 2026-12-05T16:57:00.308Z
type: automated
priority: critical
state: draft
spec: app/e2e/smoke.mjs
-->
## master password protects saved passwords @security @keychain @master

A remembered SSH password exists. Settings → Master password → Turn on: a weak password (`weakpass`) is refused with the policy (8+ characters, 3 of 4 classes); a strong one encrypts the saved secret. After «Lock now» a connect with the saved password asks for the master password; a wrong one is refused, the right one connects. A real `WM_WTSSESSION_CHANGE` lock drops the key, the unlock asks for it again, and while unlocked no dialog appears. Turn off with the password: the saved password works plain again.
