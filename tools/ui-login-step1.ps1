Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Web.Extensions

$exe = "C:\Program Files\CipherChat\cipherchat-desktop.exe"
$session = "$env:APPDATA\CipherChat\session.json"

# убить старые, запустить
Get-Process cipherchat-desktop -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 2
Start-Process -FilePath $exe
Start-Sleep 10

function Log($m) { Write-Host "[UI] $m" }

# 1) ввести email (фокус на первом поле)
[System.Windows.Forms.SendKeys]::SendWait("andranikus@yandex.ru")
Start-Sleep 1
# Tab: email -> имя -> кнопка Получить код
[System.Windows.Forms.SendKeys]::SendWait("{TAB}")
Start-Sleep 500ms
[System.Windows.Forms.SendKeys]::SendWait("{TAB}")
Start-Sleep 500ms
[System.Windows.Forms.SendKeys]::SendWait(" ")
Start-Sleep 6

Log "код запросён"
# код появится в БД — достанем позже; сейчас ждём и вводим
Start-Sleep 4

# 2) ввести код-заглушку нельзя — нужен реальный код. Проверим: появился ли pending (поле кода).
# Читаем session — пока без токена.
Get-Content $session
