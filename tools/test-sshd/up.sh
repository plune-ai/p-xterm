#!/usr/bin/env bash
# Start the test sshd on localhost:2222 with fresh RSA + ed25519 client keys in ./keys.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p keys
[ -f keys/id_ed25519 ] || ssh-keygen -q -t ed25519 -N '' -f keys/id_ed25519 -C pxterm-test
[ -f keys/id_rsa ] || ssh-keygen -q -t rsa -b 3072 -m PEM -N '' -f keys/id_rsa -C pxterm-test
# The same keys in PuTTY format (WBS 4.2.3.3): v3, v3 with passphrase `pxterm-ppk`, v2 RSA.
if [ ! -f keys/id_rsa.ppk2 ]; then
  tar -C keys -cf - id_ed25519 id_rsa | docker run --rm -i alpine:3.20 sh -c '
    apk add -q --no-cache putty >/dev/null && mkdir /k && cd /k && tar -xf - &&
    printf pxterm-ppk > /pass &&
    puttygen id_ed25519 -O private -o id_ed25519.ppk &&
    puttygen id_ed25519 -O private --new-passphrase /pass -o id_ed25519_enc.ppk &&
    puttygen id_rsa -O private --ppk-param version=2 -o id_rsa.ppk2 &&
    tar -cf - id_ed25519.ppk id_ed25519_enc.ppk id_rsa.ppk2' | tar -C keys -xf -
fi
docker build -q -t pxterm-test-sshd . >/dev/null
docker rm -f pxterm-test-sshd >/dev/null 2>&1 || true
docker run -d --name pxterm-test-sshd -p 127.0.0.1:2222:22 pxterm-test-sshd >/dev/null
# No volume mount: Windows path translation breaks it. Push the public keys in instead.
cat keys/*.pub | docker exec -i -u tester pxterm-test-sshd sh -c 'cat > ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys'
echo "test sshd: ssh -p 2222 tester@127.0.0.1 (password: tester-pass, keys: $(pwd)/keys)"

# With --no-sftp, also a second server without the sftp subsystem (SCP fallback, WBS 4.3.2).
if [ "${1:-}" = "--no-sftp" ]; then
  docker rm -f pxterm-test-sshd-nosftp >/dev/null 2>&1 || true
  docker run -d --name pxterm-test-sshd-nosftp -e PXTERM_NO_SFTP=1 -p 127.0.0.1:2223:22 pxterm-test-sshd >/dev/null
  cat keys/*.pub | docker exec -i -u tester pxterm-test-sshd-nosftp sh -c 'cat > ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys'
  echo "test sshd (no SFTP): ssh -p 2223 tester@127.0.0.1"
fi
