# Teste da saída de áudio do Windows (issue 11 de .scratch\desktop-ajustes): a chamada toca com a
# saída em 192 kHz, e o que já funcionava continua igual.
#
# Uso (por padrão contra a produção, que tem o LiveKit):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-saida.ps1
#
# Precisa de alguém falando no mesmo canal de voz (a web no celular, ou outra pessoa).

param([string]$Api = "https://call-70hr.onrender.com")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Acordando a API (o Render free pode levar um minuto)..."
$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app..."
cargo build -q -p call-desktop
if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }

Write-Host ""
Write-Host "1. Win+R > mmsys.cpl > Reprodução > a sua saída > Propriedades > Avançado: escolha a maior" -ForegroundColor Cyan
Write-Host "   taxa da lista (192000 Hz, ou a maior que houver) e clique em Aplicar. Anote a de antes." -ForegroundColor Cyan
Read-Host "Enter depois de aplicar"

$env:CALL_API_URL = $Api
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta)."

Write-Host ""
Write-Host "2. Entre num canal de voz com quem vai falar." -ForegroundColor Cyan
Read-Host "Enter quando estiverem os dois na chamada"
$alta = @(
    "você ouve quem fala, com a saída na taxa alta",
    "quem fala também ouve você"
)
foreach ($item in $alta) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

Write-Host ""
Write-Host "3. Saia da chamada, volte a saída do Windows para a taxa de antes e entre de novo." -ForegroundColor Cyan
Read-Host "Enter quando estiverem os dois na chamada"
$antes = @(
    "a lista de microfones e saídas na aba Áudio é a mesma de antes, sem 'Default -' nem 'Communication -'",
    "trocando a saída na aba Áudio no meio da chamada, o som passa para a escolhida",
    "trocando o microfone no meio da chamada, quem ouve continua ouvindo você",
    "de caixa de som (sem fone), quem fala não ouve o próprio eco",
    "o Mudo corta tudo, e desmutando volta sem chiado",
    "em 'Detecção de voz', o teclado abaixo da barra não passa",
    "fechando e abrindo o app, o microfone e a saída escolhidos continuam"
)
foreach ($item in $antes) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) {
    Write-Host "`n$($script:falhas) falha(s). Mande o $env:APPDATA\Call\log.txt (as linhas 'voz:' e 'AdmProxy')." -ForegroundColor Red
    exit 1
}
Write-Host "`nSaída de áudio OK. Rode também scripts\teste-desktop-dispositivo.ps1." -ForegroundColor Green
