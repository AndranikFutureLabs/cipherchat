import paramiko
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect('45.92.160.75', username='root', password='Ih05hUaUvbU3', timeout=20)
def run(cmd):
    _, o, e = c.exec_command(cmd, timeout=120)
    print(f"$ {cmd[:70]}")
    print(o.read().decode(errors='replace')[:800])
run("""curl -s -X POST localhost:8081/auth/register -H 'Content-Type: application/json' -d '{"email":"gptandranik@yandex.ru","display_name":"Andranik"}'""")
run("sleep 3; journalctl -u cipherchat -n 8 --no-pager | grep -iE 'mailer|DEV|smtp' | tail -5")
c.close()
