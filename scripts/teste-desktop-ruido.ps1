# Teste do cancelamento de ruído (issue 02 de .scratch\cancelamento-de-ruido): os modos Desligado,
# Padrão e Avançado na aba Áudio, trocados no meio da chamada.
#
# Uso (por padrão contra a produção, que tem o LiveKit):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-ruido.ps1
#
# Precisa de alguém ouvindo no mesmo canal de voz (a web no celular, ou outra pessoa), de fone.
# Você fala com o microfone em "Sempre aberto", para o limiar não esconder o ruído.

param([string]$Api = "https://call-70hr.onrender.com")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Acordando a API (o Render free pode levar um minuto)..."
$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app..."
cargo build -q -p call-desktop
if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }
$env:CALL_API_URL = $Api
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta)."

Write-Host ""
Write-Host "1. Engrenagem > Áudio: em Modo de entrada, 'Sempre aberto'. Veja o 'Cancelamento de ruído'." -ForegroundColor Cyan
$item = "o 'Cancelamento de ruído' aparece com Desligado, Padrão e Avançado, e o Avançado vem marcado"
Test-Step $item ((Read-Host "Confere: $($item)? (s/n)") -eq "s")

Write-Host ""
Write-Host "2. Entre num canal de voz; quem ouve entra no mesmo canal. Em cada passo, fale uma frase" -ForegroundColor Cyan
Write-Host "   digitando ao mesmo tempo e depois só digite, sem falar." -ForegroundColor Cyan
Read-Host "Enter quando estiverem os dois na chamada"
$chamada = @(
    "no Avançado, quem ouve escuta a sua voz e quase nada do teclado",
    "trocando para Padrão sem sair da chamada, o teclado volta a aparecer na hora",
    "trocando para Desligado, quem ouve escuta também o chiado de fundo do microfone",
    "voltando para Avançado, o teclado some de novo, sem reconectar",
    "no Avançado, a voz não fica metálica nem picotada",
    "no Avançado, com o som de quem ouve saindo na sua caixa (sem fone), ele não ouve o próprio eco",
    "fechando e abrindo o app, o modo escolhido continua marcado"
)
foreach ($item in $chamada) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) {
    Write-Host "`n$($script:falhas) falha(s). Mande o $env:APPDATA\Call\log.txt (as linhas 'voz: cancelamento de ruído')." -ForegroundColor Red
    exit 1
}
Write-Host "`nCancelamento de ruído OK." -ForegroundColor Green
