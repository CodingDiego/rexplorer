# OpenSSH test server for scripts\sftp-check.ps1 (run in a local Docker context, published on 127.0.0.1 only). It holds
# no secret: the login password and the user's public key are handed in at run time, and a new ed25519 host key is
# made each time a container starts, so a second container is a server whose key changed.
FROM alpine:3.25.1
RUN apk add --no-cache openssh-server openssh-sftp-server \
 && adduser -D -s /bin/sh tester \
 && rm -f /etc/ssh/ssh_host_* \
 && mkdir -p /home/tester/.ssh "/home/tester/docs/sub dir" && chmod 700 /home/tester/.ssh \
 && cd /home/tester/docs \
 && printf 'hello sftp\n' > plain.txt \
 && printf 'inner\n' > "sub dir/inner.txt" \
 && printf 'x\n' > "ñandú über.txt" \
 && printf 'nl\n' > "$(printf 'new\nline.txt')" \
 && printf 'x' > "trailing dot." \
 && printf 'x' > CON.txt \
 && head -c 3000000 /dev/urandom > big.bin \
 && ln -s /etc/passwd link-to-passwd \
 && chown -R tester:tester /home/tester
COPY sshd_config /etc/ssh/sshd_config
EXPOSE 22
CMD ["/bin/sh", "-c", "ssh-keygen -q -t ed25519 -N '' -f /etc/ssh/ssh_host_ed25519_key && exec /usr/sbin/sshd -D -e"]
