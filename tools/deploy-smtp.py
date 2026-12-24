import threading, time, paramiko

c = paramiko.SSHClient()
c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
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

run('cd /opt/cipherchat && git pull origin main 2>&1 | tail -1', 300)
rc = run('/root/.cargo/bin/cargo build --release -p cipherchat-server 2>&1 | tail -2', 5400)
if rc != 0:
    print('BUILD FAILED'); import sys; sys.exit(1)
run("sed -i 's|Environment=SMTP_HOST=.*|Environment=SMTP_HOST=185.221.215.156|; s|Environment=SMTP_PORT=.*|Environment=SMTP_PORT=18465|' /etc/systemd/system/cipherchat.service")
run('systemctl daemon-reload && systemctl restart cipherchat && sleep 4 && systemctl is-active cipherchat')
run("""curl -s -m 60 -X POST localhost:8081/auth/register -H 'Content-Type: application/json' -d '{"email":"gptandranik@yandex.ru","display_name":"Andranik"}'""")
run("sleep 5; journalctl -u cipherchat -n 10 --no-pager | grep -iE 'SMTP|mailer' | tail -4")
c.close()
print('DONE')
