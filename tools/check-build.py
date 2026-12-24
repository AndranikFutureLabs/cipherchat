import paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('45.92.160.75', username='root', password='Ih05hUaUvbU3', timeout=20)
def run(cmd):
    _, o, e = c.exec_command(cmd, timeout=90)
    print(f"$ {cmd[:70]}")
    print(o.read().decode(errors='replace')[:500])
run("ls -la /opt/cipherchat/target/release/cipherchat-server; cd /opt/cipherchat && git log --oneline -1; git status --short | head -3")
run("grep -rn 'builder_dangerous' src/ 2>/dev/null | head -2")
c.close()
