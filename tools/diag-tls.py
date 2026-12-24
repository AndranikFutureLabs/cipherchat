import paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('45.92.160.75', username='root', password='Ih05hUaUvbU3', timeout=20)
def run(cmd, t=90):
    _, o, e = c.exec_command(cmd, timeout=t)
    print(f"$ {cmd[:70]}")
    print(o.read().decode(errors='replace')[:700])
run("grep SMTP /etc/systemd/system/cipherchat.service")
run("systemctl show cipherchat -p Environment | tr ' ' '\\n' | grep SMTP")
run("timeout 15 openssl s_client -connect 185.221.215.156:18465 -quiet </dev/null 2>&1 | head -5")
run("systemctl is-active cipherchat; journalctl -u cipherchat --since '3 min ago' --no-pager | grep -iE 'SMTP' | tail -3")
c.close()
