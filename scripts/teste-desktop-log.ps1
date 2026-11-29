# Teste da issue 06 (desktop-ajustes): log em %APPDATA%\Call\log.txt e aviso quando a conexão de
# envio do áudio não abre.
#
# Uso (com a API rodando; por padrão a local):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-log.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-log.ps1 -Api https://call-70hr.onrender.com

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$versao = (Select-String -Path "$PSScriptRoot\..\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$log = Join-Path $env:APPDATA "Call\log.txt"
$antes = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }

Write-Host "Compilando o app..."
cargo build -q -p call-desktop
Write-Host ""
Write-Host "O app vai abrir. Faça os passos abaixo e feche a janela para responder." -ForegroundColor Cyan
Write-Host "  1. Entre e clique num canal de voz (pode estar sozinho nele)."
Write-Host "  2. Espere uns 20 s: embaixo continua 'Voz conectada', em verde, sem aviso vermelho."
Write-Host "  3. Saia da voz e feche o app."
$env:CALL_API_URL = $Api
cargo run -q -p call-desktop

$novo = ""
if (Test-Path $log) {
    $stream = [System.IO.File]::Open($log, "Open", "Read", "ReadWrite")
    $stream.Seek([Math]::Min($antes, $stream.Length), "Begin") | Out-Null
    $novo = (New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8)).ReadToEnd()
    $stream.Close()
}
Test-Step "o log existe em $log" (Test-Path $log)
Test-Step "o log registrou a abertura da versão $versao" ($novo -match "Call $([regex]::Escape($versao)) abrindo")
Test-Step "o log registrou que o envio do áudio conectou" ($novo -match "voz: envio do áudio conectado")
$resposta = Read-Host "Confere: o painel mostrou 'Voz conectada' sem aviso vermelho? (s/n)"
Test-Step "a chamada normal não mostra o aviso" ($resposta -eq "s")

Write-Host ""
Write-Host "Últimas linhas do log:" -ForegroundColor Cyan
Get-Content $log -Tail 8 -Encoding UTF8

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nIssue 06 (log e aviso de voz) OK." -ForegroundColor Green
