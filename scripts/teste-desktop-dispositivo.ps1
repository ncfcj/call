# Teste da issue 07 (desktop-ajustes): o microfone e a saída salvos funcionam ao entrar na voz, sem
# precisar trocar e destrocar nas Configurações.
#
# Uso (por padrão contra a produção, que tem o LiveKit):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-dispositivo.ps1
#
# Precisa de alguém no mesmo canal de voz (a web no celular, ou outra pessoa) para ouvir você e
# falar com você.

param([string]$Api = "https://call-70hr.onrender.com")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$log = Join-Path $env:APPDATA "Call\log.txt"
$antes = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }

Write-Host "Acordando a API (o Render free pode levar um minuto)..."
$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app..."
cargo build -q -p call-desktop
if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }
Write-Host ""
Write-Host "O app vai abrir. Faça os passos abaixo e feche a janela para responder." -ForegroundColor Cyan
Write-Host "  1. Na engrenagem (Configurações), escolha um microfone e uma saída que NÃO sejam o"
Write-Host "     'Padrão do sistema' (o seu fone, por exemplo). Feche as Configurações."
Write-Host "  2. Entre no canal de voz, confira que vocês se ouvem e saia. Repita umas cinco vezes"
Write-Host "     (a primeira logo depois de abrir o app; numa delas, entre sozinho e peça para a"
Write-Host "     outra pessoa entrar depois),"
Write-Host "     sem mexer nas Configurações no meio."
Write-Host "  3. Feche o app."
$env:CALL_API_URL = $Api
cargo run -q -p call-desktop

$novo = ""
if (Test-Path $log) {
    $stream = [System.IO.File]::Open($log, "Open", "Read", "ReadWrite")
    $stream.Seek([Math]::Min($antes, $stream.Length), "Begin") | Out-Null
    $novo = (New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8)).ReadToEnd()
    $stream.Close()
}
Test-Step "o log registrou o microfone escolhido" ($novo -match "voz: microfone ")
Test-Step "o log registrou a saída escolhida" ($novo -match "voz: saída ")
Test-Step "nenhum dispositivo falhou ao abrir" (-not ($novo -match "não abriu \("))
Test-Step "o AEC do Windows não ligou" (-not ($novo -match "Playout must be started before recording"))
$resposta = Read-Host "Confere: em todas as entradas vocês se ouviram, sem trocar nada nas Configurações? (s/n)"
Test-Step "o dispositivo salvo funciona em toda entrada" ($resposta -eq "s")

Write-Host ""
Write-Host "Linhas de dispositivo no log:" -ForegroundColor Cyan
$novo -split "`n" | Where-Object { $_ -match "voz: (microfone|saída|o microfone|a saída)" } | Select-Object -Last 12

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nIssue 07 (dispositivo salvo) OK." -ForegroundColor Green
