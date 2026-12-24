import paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('45.92.160.75', username='root', password='Ih05hUaUvbU3', timeout=20)
def run(cmd, t=150):
    _, o, _ = c.exec_command(cmd, timeout=t)
    print(f"$ {cmd[:70]}")
    print(o.read().decode(errors='replace')[:600])
run("curl -s -m 90 -X POST localhost:8081/auth/register -H 'Content-Type: application/json' -d '{\"email\":\"gptandranik@yandex.ru\",\"display_name\":\"Andranik\"}'")
run("sleep 5; journalctl -u cipherchat --since '3 min ago' --no-pager | grep -iE 'SMTP|DEV' | tail -4")
c.close()
