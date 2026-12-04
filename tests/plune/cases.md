<!-- suite
id: bb0e5142-8c8d-470c-a7f5-d654fb980b3b
updatedAt: 2026-12-04T21:41:16.683Z
-->
# PXterm > Import > MobaXterm

Import of MobaXterm sessions and stored credentials (`crates/pxterm-import`). Fixture: `crates/pxterm-import/tests/fixtures/reference.mxtsessions` (synthetic hosts, CP1252 + CRLF).

<!-- test
id: 22763c35-3945-463e-bdff-09dfe0273a92
updatedAt: 2026-12-04T21:41:16.683Z
type: automated
priority: high
state: draft
spec: crates/pxterm-import/tests/integration.rs:40
-->
## bookmark folders keep their hierarchy @import @mobaxterm

Folders from `[Bookmarks_N]` `SubRep=` become nested folders in the import result.

<!-- test
id: d415d798-f6c8-47fd-8ca0-5e623d1b94ff
updatedAt: 2026-12-04T21:41:16.683Z
type: automated
priority: critical
state: draft
spec: crates/pxterm-import/tests/integration.rs:51
-->
## all five reference session types parse @import @mobaxterm @smoke

SSH, RDP, VNC, SFTP and Browser lines of the reference fixture parse into typed sessions with host, port, user, keys, gateways and proxy.

<!-- test
id: fa9261b3-4d7f-4163-94db-f9c02bfa848d
updatedAt: 2026-12-04T21:41:16.683Z
type: automated
priority: normal
state: draft
spec: crates/pxterm-import/tests/integration.rs:111
-->
## ssh_config export of SSH sessions @import @sshconfig

<!-- test
id: d8fa6f3c-eb66-470e-998b-aab7e554a3ca
updatedAt: 2026-12-04T21:41:16.683Z
type: automated
priority: high
state: draft
spec: crates/pxterm-import/tests/integration.rs:145
-->
## stored passwords decrypt with the machine-keyed scheme @import @credentials @security

<!-- test
id: 1d1cb3a6-1ce2-4dee-abcb-1c24e40fd84b
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: high
state: draft
-->
## import a real MobaXterm.ini through the POC sidebar @import @poc

## Preconditions

A `MobaXterm.ini` exported from MobaXterm with at least two folders and one SSH session. PXterm POC running (`npm run tauri dev` in `poc/`).

## Steps

* Press Import in the sidebar and pick the ini file
  *Expected*: the sidebar shows the folder tree with every session of the ini
* Click an SSH session
  *Expected*: host, port, user and key path fill the SSH form; the password field stays empty
* Import the same file with a wrong master password
  *Expected*: a readable error, the sidebar keeps its previous content

<!-- suite
id: 027d2899-570f-415d-afbe-d428ae004a2d
updatedAt: 2026-12-04T21:41:16.683Z
-->
# PXterm > SSH > Connection

SSH terminal tab in the POC against the test host from `tools/test-sshd` (`bash tools/test-sshd/up.sh`, 127.0.0.1:2222, user `tester`).

<!-- test
id: 4716edd7-cb68-4565-b06e-f896c6a7f9f9
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: critical
state: draft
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
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: critical
state: draft
-->
## connect with an ed25519 key @ssh @auth

## Preconditions

Test sshd running; key `tools/test-sshd/keys/id_ed25519`.

## Steps

* Connect as `tester` with the ed25519 private key and no password
  *Expected*: the remote prompt appears; no password prompt

<!-- test
id: 3fb52e96-4b98-4815-a01a-c0d8ce1fa37f
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: high
state: draft
-->
## connect with an RSA PEM key @ssh @auth

## Preconditions

Test sshd running; key `tools/test-sshd/keys/id_rsa` (PEM).

## Steps

* Connect as `tester` with the RSA private key
  *Expected*: the remote prompt appears; no password prompt

<!-- test
id: cd215232-3534-48d3-8aa1-6926840f1742
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: high
state: draft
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
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: high
state: draft
-->
## close the tab disconnects cleanly @ssh

## Steps

* Connect, then close the tab
  *Expected*: the tab disappears, the status bar count drops by one
* On the host, run `who` from another session
  *Expected*: the closed session is gone

<!-- test
id: fa303e45-67a0-48b4-b231-800e66618791
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: high
state: draft
-->
## remote exit closes the session @ssh

## Steps

* Connect, then type `exit`
  *Expected*: the tab shows that the session ended; typing does nothing; no error dialog

<!-- test
id: d3f94426-ee11-4cf2-a859-03b2ceefc3ce
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: high
state: draft
-->
## wrong password shows a readable error @ssh @negative

## Steps

* Connect as `tester` with password `wrong`
  *Expected*: an authentication error is shown in the UI; no silent hang, no crash

<!-- test
id: 5a65866e-cbe1-4b1e-8799-067b13e4e46a
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: normal
state: draft
-->
## unreachable host and closed port fail fast @ssh @negative

## Steps

* Connect to 192.0.2.1:22 (TEST-NET, unroutable)
  *Expected*: a timeout error within the connect timeout, the UI stays responsive
* Connect to 127.0.0.1:2299 (nothing listening)
  *Expected*: «connection refused» error at once

<!-- test
id: c49d6e6a-6ecf-43c7-91bf-3b4b313109e2
updatedAt: 2026-12-04T22:03:46.354Z
type: manual
priority: high
state: draft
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
updatedAt: 2026-12-04T22:09:20.494Z
type: manual
priority: high
state: draft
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
updatedAt: 2026-12-04T22:09:20.494Z
type: manual
priority: high
state: draft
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
updatedAt: 2026-12-04T21:41:16.683Z
-->
# PXterm > SSH > Host keys

Trust of server host keys (WBS 4.1.2). Today the POC accepts any key; these cases describe the required behaviour.

<!-- test
id: e4f9b935-e8da-4e53-ac0e-6b6c879c70a2
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: critical
state: draft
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
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: critical
state: draft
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
updatedAt: 2026-12-04T22:00:04.802Z
type: manual
priority: high
state: draft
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
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: high
state: draft
-->
## list and navigate directories @sftp @smoke

## Steps

* Connect to the test host and open the SFTP panel
  *Expected*: the listing of the start directory with names, sizes, dates
* Double-click `/etc`
  *Expected*: the panel shows `/etc`; going up returns to the parent

<!-- test
id: a8883e57-0220-4c7b-9444-22b9af3cfd0d
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: high
state: draft
-->
## download and upload a file @sftp

## Steps

* Download `/etc/os-release` to a local folder
  *Expected*: the local file matches the remote one byte for byte
* Upload a local 1 MB file to `/home/tester`
  *Expected*: `ls -l` in the terminal shows it with the same size

<!-- test
id: 42d19b94-8ad1-463d-89ab-6888d2529400
updatedAt: 2026-12-04T22:00:04.802Z
type: manual
priority: critical
state: draft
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
updatedAt: 2026-12-04T21:41:16.683Z
type: manual
priority: normal
state: draft
-->
## broadcast input goes to every open tab @terminal @broadcast

## Steps

* Open two SSH tabs to the test host and enable Broadcast
  *Expected*: a red broadcast indicator in the status bar
* Type `echo both` in one tab
  *Expected*: both tabs show `echo both` and its output once
* Disable Broadcast and type in one tab
  *Expected*: only that tab receives input
