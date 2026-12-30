Get-Process cipherchat-desktop -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 2
Start-Process -FilePath "C:\Program Files\CipherChat\cipherchat-desktop.exe"
Start-Sleep 12
Get-Content "$env:APPDATA\CipherChat\logs\cipherchat.log" -Tail 8 -Encoding UTF8
