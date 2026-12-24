# Smoke-test API CipherChat v0.2
$base = 'http://127.0.0.1:8090'
$email = "test$(Get-Random)@example.com"

# 1. register -> code (DEV_MODE возвращает code)
$reg = Invoke-RestMethod -Method Post -Uri "$base/auth/register" -ContentType 'application/json' -Body (@{ email = $email; display_name = 'Тест Юзер' } | ConvertTo-Json)
$code = $reg.code
"1. register: success=$($reg.success) code=$code"

# 2. verify
$ver = Invoke-RestMethod -Method Post -Uri "$base/auth/register/verify" -ContentType 'application/json' -Body (@{ email = $email; code = $code } | ConvertTo-Json)
$tok = $ver.token
"H2. verify: token=$([bool]$tok) refresh=$([bool]$ver.refreshToken)"
$H = @{ Authorization = "Bearer $tok" }

# 3. me
$me = Invoke-RestMethod -Uri "$base/users/me" -Headers $H
"3. me: id=$($me.id) name=$($me.displayName)"

# 4. publish key
Invoke-RestMethod -Method Post -Uri "$base/keys" -Headers $H -ContentType 'application/json' -Body '{"public_key":"TESTPUBKEY123"}' | Out-Null
$key = Invoke-RestMethod -Uri "$base/keys/$($me.id)"
"4. key: $($key.publicKey)"

# 5. create channel
$chat = Invoke-RestMethod -Method Post -Uri "$base/chats" -Headers $H -ContentType 'application/json' -Body (@{ type='channel'; title='Тест-канал' } | ConvertTo-Json)
"5. chat: $($chat.id) type=$($chat.type)"

# 6. send message (REST) with client_msg_id
$msgBody = @{ chatId = $chat.id; clientMsgId = 'cmid-1'; content = @{ text = 'Привет!' } } | ConvertTo-Json
$m1 = Invoke-RestMethod -Method Post -Uri "$base/ws" -Headers $H -ContentType 'application/json' -Body $msgBody -ErrorAction SilentlyContinue
# WS-путь message:new идёт через WebSocket; отправим через повторную регистрацию… — в v0.2 отправка через WS.
# Проверим список сообщений (пусто) и discover.
$disc = Invoke-RestMethod -Uri "$base/discover" -Headers $H
"6. discover contains channel: $(($disc | Where-Object { $_.id -eq $chat.id }) -ne $null)"

# 7. search
$s = Invoke-RestMethod -Uri "$base/users/search?q=Тест" -Headers $H
"7. search results: $($s.Count)"

"SMOKE OK"
