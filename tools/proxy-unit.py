import paramiko, time

c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('185.221.215.156', username='root', password='zIxwAU279R', timeout=20)

unit = '''[Unit]
Description=SMTP proxy 18465 -> smtp.yandex.ru:465 (for CipherChat VPS)
After=network.target

[Service]
ExecStart=/usr/bin/socat TCP-LISTEN:18465,fork,reuseaddr TCP:smtp.yandex.ru:465
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
'''
sftp = c.open_sftp()
with sftp.open('/etc/systemd/system/smtp-proxy.service', 'w') as f:
    f.write(unit)
sftp.close()

def run(cmd):
    _, o, e = c.exec_command(cmd, timeout=60)
    print(f"$ {cmd[:60]}")
    print(o.read().decode(errors='replace')[:400])
run('systemctl daemon-reload && systemctl enable --now smtp-proxy && sleep 2 && systemctl is-active smtp-proxy')
run("ss -tlnp | grep 18465 && echo PROXY_LISTENING")
c.close()

# Проверка с нового VPS
c2 = paramiko.SSHClient(); c2.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c2.connect('45.92.160.75', username='root', password='Ih05hUaUvbU3', timeout=20)
_, o, _ = c2.exec_command("timeout 8 bash -c 'cat < /dev/null > /dev/tcp/185.221.215.156/18465' && echo PROXY_TCP_OK || echo PROXY_TCP_FAIL", timeout=30)
print(o.read().decode())
c2.close()
