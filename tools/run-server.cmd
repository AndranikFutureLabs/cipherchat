@echo off
set DATABASE_URL=postgres://postgres@localhost:5433/cipherchat
set PORT=8090
set DEV_MODE=1
set RUST_LOG=info
C:\AI\CipherChat\target\debug\cipherchat-server.exe > C:\AI\CipherChat\tools\server.log 2>&1
