# test-sshd

Disposable OpenSSH server for PXterm tests (WBS 4.1.1.1).

```sh
bash tools/test-sshd/up.sh            # build + start on 127.0.0.1:2222
bash tools/test-sshd/up.sh --no-sftp  # also a second server without SFTP on 127.0.0.1:2223
docker rm -f pxterm-test-sshd         # stop
docker rm -f pxterm-test-sshd-nosftp  # stop the no-SFTP one
```

- User `tester`, password `tester-pass` (test-only).
- Client keys `keys/id_ed25519` and `keys/id_rsa` (PEM) are generated on first run and are not committed.
- SFTP subsystem enabled, TCP forwarding allowed.
- The `--no-sftp` variant (`PXTERM_NO_SFTP=1`) drops the sftp subsystem but keeps `scp`: the stand-in for servers where the file panel must fall back to SCP (WBS 4.3.2).
