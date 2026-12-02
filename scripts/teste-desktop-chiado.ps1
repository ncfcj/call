# Teste da issue 04 (desktop-ajustes): sem chiado ao desmutar ou apertar o Push-to-Talk.
#
# Uso (por padrão contra a produção, que tem o LiveKit):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-chiado.ps1
#
# Precisa de alguém ouvindo no mesmo canal de voz (a web no celular, ou outra pessoa), com fone,
# para dizer se ouve chiado e se o mudo vaza som.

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
Write-Host "1. Antes de entrar, ligue 'Mudo' no app. Entre no canal de voz; quem ouve entra no mesmo canal." -ForegroundColor Cyan
Read-Host "Enter quando estiverem os dois na chamada, você mudo"

$itens = @(
    "entrando mudo, quem ouve não escuta nada seu (nem um estalo ao entrar)",
    "desligando o 'Mudo' e falando logo em seguida, quem ouve não escuta chiado no começo",
    "ligando e desligando o 'Mudo' umas cinco vezes, nenhuma volta chia",
    "no modo 'Apertar para falar' (engrenagem, Modo de entrada, 'Escolher tecla'), cada aperto abre sem chiado e soltar corta em menos de meio segundo",
    "sem apertar a tecla, quem ouve não escuta nada (nem respiração ou teclado)",
    "trocar o microfone nas Configurações durante a chamada continua funcionando"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nIssue 04 (chiado ao desmutar) OK." -ForegroundColor Green
