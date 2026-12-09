$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$RustExe = Join-Path $Root "backend-rust\target\release\instatikyou-server.exe"

Write-Host "Iniciando InstaTikYou Studio (Rust) em http://127.0.0.1:8000 ..." -ForegroundColor Yellow
Start-Job -ScriptBlock {
    Start-Sleep -Seconds 2
    Start-Process "http://127.0.0.1:8000"
} | Out-Null

Set-Location $Root
if (Test-Path $RustExe) {
    & $RustExe
} else {
    $Backend = Join-Path $Root "backend"
    Set-Location $Backend
    python run_server.py
}
