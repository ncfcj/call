# Teste dos ajustes da chamada privada no app desktop, só com o que ainda não foi aprovado: os blocos
# maiores, os controles colados embaixo da faixa, a faixa com 65% da janela de início e o volume da
# outra pessoa no botão direito. O teste completo da chamada é o scripts\teste-desktop-chamada-privada.ps1.
#
# Aponta para a API na nuvem, onde está o seu amigo: ligue para alguém de verdade, em outro
# computador. O script não cria contas (o cadastro lá pede o código de convite).
#
# Uso (sem servidor local):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-chamada-ajustes.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-chamada-ajustes.ps1 -Api https://outra-api

param([string]$Api = "https://call-70hr.onrender.com")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

Write-Host "Acordando a API em $Api (o plano grátis dorme; pode levar um minuto)..."
$health = Invoke-Api GET "/health"
Test-Step "a API respondeu (200)" ($health.Status -eq 200) "(status $($health.Status))"
if ($health.Status -ne 200) { exit 1 }
Write-Host "   Servidor na v$($health.Body.version). Estas mudanças são só do app, valem com ele."

Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
$env:CALL_API_URL = $Api
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

Write-Host "1. A faixa da chamada." -ForegroundColor Cyan
Write-Host "   Entre com a sua conta, maximize a janela e ligue para um amigo que esteja com o Call aberto."
Read-Host "Enter quando ele tiver atendido" | Out-Null
Confirm-Step "a faixa escura ocupa uns dois terços da altura, e as mensagens o terço de baixo"
Confirm-Step "os dois blocos estão bem maiores que antes, lado a lado no meio da faixa"
Confirm-Step "o microfone, o headset e o desligar ficam colados na borda de baixo da faixa, e não logo embaixo dos blocos"
Write-Host "   Arraste a borda de baixo da faixa para cima, até parar."
Confirm-Step "os blocos encolheram junto e nada ficou cortado"
Write-Host "   Arraste de volta para baixo."
Confirm-Step "os blocos cresceram de novo, até um limite"

Write-Host ""
Write-Host "2. O volume do seu amigo." -ForegroundColor Cyan
Write-Host "   Clique com o botão direito na foto (no bloco) dele."
Confirm-Step "abriu o menu com o nome dele, 'VOLUME DO USUÁRIO' e o slider em 100%, como na voz dos servidores"
Write-Host "   Peça para ele falar e arraste o slider para 30%."
Confirm-Step "a voz dele ficou mais baixa, e o número mudou para 30%"
Write-Host "   Feche o menu, desligue e ligue de novo; quando ele atender, abra o menu dele outra vez."
Confirm-Step "o volume continua em 30%"
Write-Host "   Volte o slider para 100% e desligue."

Write-Host ""
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
