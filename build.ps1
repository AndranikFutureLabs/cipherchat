# Сборка CipherChat: VS dev-среда + локальный CARGO_HOME + openssl-git.
param([string]$Task = "check")

$env:GIT_CONFIG_GLOBAL = "$PSScriptRoot\.cargo\gitconfig"
$env:CARGO_HOME = "$PSScriptRoot\.cargo-home"
$env:CARGO_NET_RETRY = "20"

$vcvars = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
$cmd = "call `"$vcvars`" >nul 2>&1 && cargo $Task"
cmd /c $cmd
exit $LASTEXITCODE
