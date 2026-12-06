# PXterm traceability — requirement → test case

Links between the requirements in `requirements.md` and the cases in `cases.md`, by exact case
title. Imported with `plune requirements links`. A requirement with no row has no case yet.

| Requirement | Test |
|-------------|------|
| WBS-4.1.1.2 | connect with a password and run commands @ssh @smoke<br>resize the window during a session @ssh @terminal<br>close the tab disconnects cleanly @ssh<br>remote exit closes the session @ssh |
| WBS-4.1.1.3 | connect with an ed25519 key @ssh @auth<br>connect with an RSA PEM key @ssh @auth |
| WBS-4.1.1.4 | wrong password shows a readable error @ssh @negative<br>unreachable host and closed port fail fast @ssh @negative |
| WBS-4.1.2.1 | first connection asks to trust the host key @ssh @security @known_hosts |
| WBS-4.1.2.2 | changed host key blocks the connection @ssh @security @known_hosts |
| WBS-4.1.2.3 | first connection asks to trust the host key @ssh @security @known_hosts<br>changed host key blocks the connection @ssh @security @known_hosts<br>declining the trust dialog does not connect @ssh @security @known_hosts |
| WBS-4.1.3.2 | connection drop reconnects and keeps the scrollback @ssh @reconnect<br>reconnect never trusts a changed host key |
| WBS-4.1.3.3 | unreachable host and closed port fail fast @ssh @negative |
| WBS-4.1.4.1 | SSH agent login @ssh @auth @agent |
| WBS-4.1.4.2 | a wrong password is never saved in the keychain |
| WBS-4.1.4.3 | remembered password connects without typing it @ssh @keychain @security |
| WBS-4.2.1.3 | import a real MobaXterm.ini through the POC sidebar @import @poc<br>bookmark folders keep their hierarchy @import @mobaxterm<br>all five reference session types parse @import @mobaxterm @smoke<br>an unknown MobaXterm session type is kept, not dropped |
| WBS-4.2.2.1 | stored passwords decrypt with the machine-keyed scheme @import @credentials @security |
| WBS-4.2.2.2 | master password protects saved passwords @security @keychain @master |
| WBS-4.2.2.3 | master password protects saved passwords @security @keychain @master |
| WBS-4.2.3.1 | import PuTTY sessions from the Windows registry @import @putty |
| WBS-4.2.3.2 | import an mRemoteNG confCons.xml through the sidebar @import @mremoteng<br>import a CSV sessions file through the sidebar @import @csv |
| WBS-4.2.3.3 | connect with a PuTTY .ppk key @ssh @auth @putty |
| WBS-4.2.3.4 | import hosts from ~/.ssh/config with suggestions @import @sshconfig |
| WBS-4.2.4.1 | rename a saved session in the tree @sessions @tree<br>delete a saved session and undo it @sessions @tree<br>drag a session into a folder @sessions @tree |
| WBS-4.2.4.2 | search filters the session tree @sessions @tree @search<br>pin a session to the top of the tree @sessions @tree |
| WBS-4.3.1.1 | transfers queue with progress and a clean cancel @sftp<br>a finished download lands whole on disk @sftp |
| WBS-4.3.1.2 | transfers queue with progress and a clean cancel @sftp |
| WBS-4.3.3.1 | the SFTP panel follows the terminal directory @sftp @follow |
| WBS-4.3.3.2 | the SFTP panel follows the terminal directory @sftp @follow |
| WBS-4.3.4.1 | file operations in the SFTP panel @sftp |
| WBS-4.3.4.2 | files dropped from the OS upload into the listed directory @sftp |
