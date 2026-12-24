import paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('185.221.215.156', username='root', password='zIxwAU279R', timeout=20)
def run(cmd):
    _, o, e = c.exec_command(cmd, timeout=60)
    print(f"$ {cmd[:70]}")
    print(o.read().decode(errors='replace')[:400])
run("timeout 10 bash -c 'cat < /dev/null > /dev/tcp/smtp.yandex.ru/465' && echo TCP465_OK || echo TCP465_FAIL")
run("which socat || (apt-get install -y -qq socat >/dev/null 2>&1 && echo installed)")
# Постоянный прокси: 1846 -> smtp.yandex.ru:465 через systemd-run
run("pkill -f 'socat TCP-LISTEN:18465' ; nohup socat TCP-LISTEN:18465,fork,reuseaddr TCP:smtp.yandex.ru:465 >/dev/null 2>&1 & sleep 1; ss -tlnp | grep 18465 && echo PROXY_UP")
c.close()
