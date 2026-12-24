import paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('45.92.160.75', username='root', password='Ih05hUaUvbU3', timeout=20)
def run(cmd):
    _, o, _ = c.exec_command(cmd, timeout=90)
    print(f"$ {cmd[:70]}")
    print(o.read().decode(errors='replace')[:600])
run("cd /opt/cipherchat && git log --oneline -1 && grep -c builder_dangerous crates/server/src/mailer.rs; ls -la target/release/cipherchat-server")
run("systemctl show cipherchat -p ExecMainStartTimestamp,ExecMainPID")
run("timeout 12 bash -c 'exec 3<>/dev/tcp/185.221.215.156/18465; echo test' && echo TCP_WRITE_OK || echo TCP_WRITE_FAIL")
c.close()
