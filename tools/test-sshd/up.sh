#!/usr/bin/env bash
# Start the test sshd on localhost:2222 with fresh RSA + ed25519 client keys in ./keys.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p keys
[ -f keys/id_ed25519 ] || ssh-keygen -q -t ed25519 -N '' -f keys/id_ed25519 -C pxterm-test
[ -f keys/id_rsa ] || ssh-keygen -q -t rsa -b 3072 -m PEM -N '' -f keys/id_rsa -C pxterm-test
docker build -q -t pxterm-test-sshd . >/dev/null
docker rm -f pxterm-test-sshd >/dev/null 2>&1 || true
docker run -d --name pxterm-test-sshd -p 127.0.0.1:2222:22 pxterm-test-sshd >/dev/null
# No volume mount: Windows path translation breaks it. Push the public keys in instead.
cat keys/*.pub | docker exec -i -u tester pxterm-test-sshd sh -c 'cat > ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys'
echo "test sshd: ssh -p 2222 tester@127.0.0.1 (password: tester-pass, keys: $(pwd)/keys)"
