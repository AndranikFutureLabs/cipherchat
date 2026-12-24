import paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('45.92.160.75', username='root', password='Ih05hUaUvbU3', timeout=20)
def run(cmd, t=90):
    _, o, e = c.exec_command(cmd, timeout=t)
    print(f"$ {cmd[:70]}")
    print(o.read().decode(errors='replace')[:600], e.read().decode(errors='replace')[:300])
run("timeout 10 bash -c 'cat < /dev/null > /dev/tcp/smtp.yandex.ru/465' && echo TCP465_OK || echo TCP465_FAIL")
run("timeout 10 bash -c 'cat < /dev/null > /dev/tcp/smtp.yandex.ru/587' && echo TCP587_OK || echo TCP587_FAIL")
run("journalctl -u cipherchat -n 15 --no-pager | grep -iE 'SMTP|mailer' | tail -6")
c.close()
