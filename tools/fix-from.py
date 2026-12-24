import paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('45.92.160.75', username='root', password='Ih05hUaUvbU3', timeout=20)
def run(cmd):
    _, o, _ = c.exec_command(cmd, timeout=120)
    print(o.read().decode(errors='replace')[:500])
run("sed -i 's|Environment=SMTP_FROM=.*|Environment=SMTP_FROM=gptandranik@yandex.ru|' /etc/systemd/system/cipherchat.service")
run("systemctl daemon-reload && systemctl restart cipherchat && sleep 4 && systemctl is-active cipherchat")
run("""curl -s -X POST localhost:8081/auth/register -H 'Content-Type: application/json' -d '{"email":"gptandranik@yandex.ru","display_name":"Andranik"}'""")
run("sleep 4; journalctl -u cipherchat -n 6 --no-pager | grep -iE 'SMTP|mailer' | tail -3")
c.close()
