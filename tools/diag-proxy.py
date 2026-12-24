import paramiko

def conn(host, pw, cmds):
    c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    c.connect(host, username='root', password=pw, timeout=20)
    for cmd in cmds:
        _, o, e = c.exec_command(cmd, timeout=60)
        print(f"[{host}] $ {cmd[:60]}")
        print(o.read().decode(errors='replace')[:400])
    c.close()

conn('185.221.215.156', 'zIxwAU279R', [
    "pgrep -af socat; ss -tlnp | grep 18465 || echo NO_LISTEN",
    "test -x /usr/bin/socat && nohup /usr/bin/socat TCP-LISTEN:18465,fork,reuseaddr TCP:smtp.yandex.ru:465 >/tmp/socat.log 2>&1 & sleep 2; ss -tlnp | grep 18465 || echo STILL_NO",
    "iptables -L INPUT -n 2>/dev/null | head -5; ufw status 2>/dev/null | head -5",
])
conn('45.92.160.75', 'Ih05hUaUvbU3', [
    "timeout 8 bash -c 'cat < /dev/null > /dev/tcp/185.221.215.156/18465' && echo PROXY_TCP_OK || echo PROXY_TCP_FAIL",
])
