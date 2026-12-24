import threading, time, paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('45.92.160.75', username='root', password='Ih05hUaUvbU3', timeout=20)
def run(cmd, timeout=3600):
    tr = c.get_transport(); ch = tr.open_session(); ch.settimeout(timeout)
    ch.exec_command(cmd)
    def reader(f):
        while True:
            d = f.read(4096)
            if not d: break
            print(d.decode(errors='replace'), end='')
    threading.Thread(target=reader, args=(ch.makefile('rb'),), daemon=True).start()
    threading.Thread(target=reader, args=(ch.makefile_stderr('rb'),), daemon=True).start()
    while not ch.exit_status_ready(): time.sleep(2)
    code = ch.recv_exit_status(); time.sleep(1)
    print(f"\n[exit {code}] {cmd[:80]}\n")
    return code

run('cd /opt/cipherchat && git fetch origin 2>&1 | tail -1 && git reset --hard origin/main && git log --oneline -1 && grep -c builder_dangerous crates/server/src/mailer.rs', 600)
rc = run('cd /opt/cipherchat && /root/.cargo/bin/cargo build --release -p cipherchat-server 2>&1 | tail -2', 5400)
if rc != 0:
    print('BUILD FAILED'); import sys; sys.exit(1)
run('cd /opt/cipherchat && ls -la target/release/cipherchat-server')
run('systemctl restart cipherchat && sleep 4 && systemctl is-active cipherchat')
run("curl -s -m 90 -X POST localhost:8081/auth/register -H 'Content-Type: application/json' -d '{\"email\":\"gptandranik@yandex.ru\",\"display_name\":\"Andranik\"}'")
run("sleep 8; journalctl -u cipherchat --since '2 min ago' --no-pager | grep -iE 'SMTP|DEV' | tail -4")
c.close()
print('DONE')
