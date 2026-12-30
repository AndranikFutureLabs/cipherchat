Add-Type -AssemblyName System.Windows.Forms
$exe = "C:\Program Files\CipherChat\cipherchat-desktop.exe"
$session = "$env:APPDATA\CipherChat\session.json"
function Log($m) { Write-Host "[UI2] $m" }

# приложение уже запущено с открытым pending-полем кода (или на входе)
# 1) код из БД (последний login-код andranikus)
$codeTxt = ssh -o StrictHostKeyChecking=no root@185.221.215.156 "sudo -u postgres psql -d cipherchat -tAc `"SELECT code FROM email_codes WHERE email='andranikus@yandex.ru' AND purpose='login' ORDER BY created_at DESC LIMIT 1`"" 2>$null
$code = $codeTxt.Trim()
Log "код из БД: $code"
if (-not $code) { Log "кода нет — стоп"; exit 1 }

# 2) вставить код в поле (фокус: вернуться на поле кода — кликнем по центру окна над текстбоксом?)
# проще: Tab от email до поля кода, ввести
[System.Windows.Forms.SendKeys]::SendWait("{TAB}")
Start-Sleep -Milliseconds 600
[System.Windows.Forms.SendKeys]::SendWait($code)
Start-Sleep -Milliseconds 600
# Tab: код -> кнопка «Войти по коду»
[System.Windows.Forms.SendKeys]::SendWait("{TAB}")
Start-Sleep -Milliseconds 600
[System.Windows.Forms.SendKeys]::SendWait(" ")
Start-Sleep -Seconds 6

# 3) проверить session.json
$s = Get-Content $session -Raw | ConvertFrom-Json
if ($s.token) { Log "ВХОД УСПЕШЕН ✅ token получен" } else { Log "token все еще null" }
