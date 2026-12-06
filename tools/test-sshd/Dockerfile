# Disposable OpenSSH server for PXterm tests. Test-only credentials; never expose beyond localhost.
FROM alpine:3.22
RUN apk add --no-cache openssh-server openssh-sftp-server openssh-client bash \
 && ssh-keygen -A \
 && adduser -D -s /bin/bash tester \
 && echo 'tester:tester-pass' | chpasswd \
 && mkdir -p /home/tester/.ssh && chmod 700 /home/tester/.ssh && chown -R tester:tester /home/tester/.ssh \
 && printf 'PasswordAuthentication yes\nPubkeyAuthentication yes\nAllowTcpForwarding yes\nX11Forwarding no\nSubsystem sftp /usr/lib/ssh/sftp-server\nClientAliveInterval 30\nLogLevel DEBUG1\nPerSourcePenalties no\nMaxStartups 100:30:200\n' > /etc/ssh/sshd_config.d/pxterm.conf
COPY entrypoint.sh /entrypoint.sh
RUN chmod +x /entrypoint.sh
EXPOSE 22
ENTRYPOINT ["/entrypoint.sh"]
