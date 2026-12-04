# test-sshd

Disposable OpenSSH server for PXterm tests (WBS 4.1.1.1).

```sh
bash tools/test-sshd/up.sh          # build + start on 127.0.0.1:2222
docker rm -f pxterm-test-sshd       # stop
```

- User `tester`, password `tester-pass` (test-only).
- Client keys `keys/id_ed25519` and `keys/id_rsa` (PEM) are generated on first run and are not committed.
- SFTP subsystem enabled, TCP forwarding allowed.
