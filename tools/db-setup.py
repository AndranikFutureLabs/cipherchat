import psycopg2, sys
c = psycopg2.connect(host='localhost', port=5433, user='postgres', dbname='postgres')
c.autocommit = True
cur = c.cursor()
cur.execute("SELECT 1 FROM pg_database WHERE datname='cipherchat'")
if not cur.fetchone():
    cur.execute("CREATE DATABASE cipherchat")
    print("created")
else:
    print("exists")
