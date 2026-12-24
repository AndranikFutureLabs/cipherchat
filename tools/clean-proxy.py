import paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('185.221.215.156', username='root', password='zIxwAU279R', timeout=20)
def run(cmd):
    _, o, _ = c.exec_command(cmd, timeout=60)
    print(f"$ {cmd[:60]}")
    print(o.read().decode(errors='replace')[:400])
run("pkill -9 socat; sleep 2; systemctl restart smtp-proxy; sleep 3; systemctl is-active smtp-proxy; ss -tlnp | grep 18465")
run("systemctl status smtp-proxy --no-pager | head -5")
c.close()

c2 = paramiko.SSHClient(); c2.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c2.connect('45.92.160.75', username='root', password='Ih05hUaUvbU3', timeout=20)
_, o, _ = c2.exec_command("timeout 8 bash -c 'cat < /dev/null > /dev/tcp/185.221.215.156/18465' && echo PROXY_OK || echo PROXY_FAIL", timeout=30)
print(o.read().decode())
c2.close()
