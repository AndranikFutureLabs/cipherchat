import threading, time, paramiko

HOST, PW = '45.92.160.75', 'Ih05hUaUvbU3'
c = paramiko.SSHClient()
c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(HOST, username='root', password=PW, timeout=20)

def run(cmd, timeout=3600):
    tr = c.get_transport(); ch = tr.open_session(); ch.settimeout(timeout)
    ch.exec_command(cmd)
    def reader(f):
        while True:
            d = f.read(4096)
            if not d: break
            print(d.decode(errors='replace'), end='')
    t1 = threading.Thread(target=reader, args=(ch.makefile('rb'),), daemon=True)
    t2 = threading.Thread(target=reader, args=(ch.makefile_stderr('rb'),), daemon=True)
    t1.start(); t2.start()
    while not ch.exit_status_ready(): time.sleep(2)
    code = ch.recv_exit_status(); t1.join(3); t2.join(3)
    print(f"\n[exit {code}] {cmd[:80]}\n")
    return code

rc = run('cd /opt/cipherchat && git pull origin main 2>&1 | tail -2', 300)
rc = run('cd /opt/cipherchat && /root/.cargo/bin/cargo build --release -p cipherchat-server 2>&1 | tail -3', 5400)
if rc != 0:
    print('BUILD FAILED'); sys.exit(1)

unit = open(r'C:\AI\CipherChat\tools\unit.txt').read()
sftp = c.open_sftp()
with sftp.open('/etc/systemd/system/cipherchat.service', 'w') as f:
    f.write(unit)
sftp.close()
run('systemctl daemon-reload && systemctl restart cipherchat && sleep 4 && systemctl is-active cipherchat && curl -s localhost:8081/health')
c.close()
print('DEPLOY DONE')
