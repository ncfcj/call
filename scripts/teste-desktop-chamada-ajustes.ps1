# Teste dos ajustes da chamada privada no app desktop, só com o que ainda não foi aprovado: os dois
# blocos da chamada do mesmo tamanho e dentro da faixa com a janela estreita. O teste completo da
# chamada é o scripts\teste-desktop-chamada-privada.ps1.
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

Write-Host "1. Os blocos com a janela menor." -ForegroundColor Cyan
Write-Host "   Entre com a sua conta e ligue para um amigo que esteja com o Call aberto."
Read-Host "Enter quando ele tiver atendido" | Out-Null
Write-Host "   Restaure a janela (sem maximizar) e vá diminuindo a largura até o mínimo."
Confirm-Step "os dois blocos continuam do mesmo tamanho, lado a lado, encolhendo juntos sem sair da faixa"
Write-Host "   Com a janela estreita, arraste a borda direita da coluna de Amigos para a direita."
Confirm-Step "os blocos encolheram para caber no espaço que sobrou, ainda iguais"
Write-Host "   Maximize a janela."
Confirm-Step "os blocos voltaram a crescer, iguais"
Write-Host "   Desligue."

Write-Host ""
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
