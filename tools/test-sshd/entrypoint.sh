#!/bin/sh
# Run sshd in the foreground. Client keys are installed by up.sh via `docker exec`.
exec /usr/sbin/sshd -D -e
