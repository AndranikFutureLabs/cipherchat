# Smoke-test API CipherChat v0.2
import json, random, urllib.request

BASE = 'http://127.0.0.1:8090'
EMAIL = f"test{random.randint(10000,99999)}@example.com"

def call(method, path, body=None, token=None):
    req = urllib.request.Request(BASE + path, method=method, headers={
        'Content-Type': 'application/json',
        **({'Authorization': f'Bearer {token}'} if token else {}),
    }, data=json.dumps(body).encode() if body else None)
    with urllib.request.urlopen(req) as r:
        return json.loads(r.read())

reg = call('POST', '/auth/register', {'email': EMAIL, 'display_name': 'Tester'})
print('1. register:', reg.get('success'), 'code=', reg.get('code'))

ver = call('POST', '/auth/register/verify', {'email': EMAIL, 'code': reg['code']})
tok = ver['token']
print('2. verify: token =', bool(tok), 'refresh =', bool(ver.get('refreshToken')))

me = call('GET', '/users/me', token=tok)
print('3. me:', me['id'], me['displayName'])

call('POST', '/keys', {'public_key': 'TESTPUBKEY123'}, token=tok)
key = call('GET', f"/keys/{me['id']}")
print('4. key:', key['publicKey'])

chat = call('POST', '/chats', {'type': 'channel', 'title': 'Test-channel'}, token=tok)
print('5. chat:', chat['id'], chat['type'])

disc = call('GET', '/discover', token=tok)
print('6. discover has channel:', any(c['id'] == chat['id'] for c in disc))

msgs = call('GET', f"/chats/{chat['id']}/messages", token=tok)
print('7. messages list:', msgs)

print('SMOKE OK')
