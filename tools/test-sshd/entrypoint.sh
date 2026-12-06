#!/bin/sh
# Run sshd in the foreground. Client keys are installed by up.sh via `docker exec`.
# PXTERM_NO_SFTP=1 removes the sftp subsystem: the stand-in for servers where
# SFTP is unavailable and the file panel must fall back to SCP (WBS 4.3.2).
if [ "${PXTERM_NO_SFTP:-0}" = "1" ]; then
  sed -i '/^Subsystem[[:space:]]\+sftp/d' /etc/ssh/sshd_config.d/pxterm.conf
fi
exec /usr/sbin/sshd -D -e
