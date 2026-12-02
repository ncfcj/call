# Teste da issue 02 de governanca no app desktop: o que a pessoa vê quando é expulsa.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-expulsar.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-expulsar.ps1 -Api http://127.0.0.1:3001
#
# Dois robôs (o dono e um membro) criam um servidor. Você entra nele pelo app, com a sua conta,
# e o dono expulsa primeiro o outro robô e depois você. No fim, você volta pelo convite e sai
# pelo botão. Em cada passo, o script pergunta o que você viu.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
$env:CALL_API_URL = $Api
# O exe direto, noutra janela: um Ctrl+C no script não fecha o app junto.
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

$sufixo = Get-Random -Maximum 99999
Write-Host "Robôs"
$dono = New-User "dono$sufixo"
$rafa = New-User "rafa$sufixo"
$donoId = (Invoke-Api GET "/users/@me" $null $dono).Body.id
$rafaId = (Invoke-Api GET "/users/@me" $null $rafa).Body.id
$nome = "Expulsar $sufixo"
$guild = (Invoke-Api POST "/guilds" @{ name = $nome } $dono).Body
$g = $guild.id
Invoke-Api POST "/invites/$($guild.invite_code)" $null $rafa | Out-Null

Write-Host ""
Write-Host "1. No app, entre com a sua conta (ou cadastre uma) e entre no servidor pelo convite:" -ForegroundColor Cyan
Write-Host "   $($guild.invite_code)" -ForegroundColor Yellow
Write-Host "   Depois entre no canal de voz do servidor '$nome'."
Read-Host "Enter quando estiver na chamada" | Out-Null

$voce = @(@((Invoke-Api GET "/guilds/$g/members" $null $dono).Body) | Where-Object { $_.user.id -ne $donoId -and $_.user.id -ne $rafaId })
if ($voce.Count -ne 1) { throw "Esperava você entre os membros de '$nome'; achei $($voce.Count) pessoa(s) além dos robôs." }
$voceId = $voce[0].user.id
Write-Host "Você está no servidor como $($voce[0].user.username).`n"

Write-Host "2. O dono expulsa o rafa$sufixo. Olhe a lista de membros." -ForegroundColor Cyan
$r = Invoke-Api DELETE "/guilds/$g/members/$rafaId" $null $dono
Test-Step "o dono expulsa o rafa (204)" ($r.Status -eq 204) "(status $($r.Status))"
Confirm-Step "o rafa$sufixo sumiu da lista de membros, sem aviso para você"

Write-Host ""
Write-Host "3. Agora o dono expulsa você. Olhe o app." -ForegroundColor Cyan
Read-Host "Enter para expulsar" | Out-Null
$r = Invoke-Api DELETE "/guilds/$g/members/$voceId" $null $dono
Test-Step "o dono expulsa você (204)" ($r.Status -eq 204) "(status $($r.Status))"
Confirm-Step "apareceu o aviso 'Você foi removido do servidor $nome.'"
Confirm-Step "'$nome' saiu da barra de servidores e o app abriu outro servidor (ou a tela sem servidor)"
Confirm-Step "você saiu da chamada de voz (os botões de voz sumiram)"

Write-Host ""
Write-Host "4. Entre de novo pelo mesmo convite: $($guild.invite_code)" -ForegroundColor Cyan
Read-Host "Enter quando estiver de volta" | Out-Null
$volta = @(@((Invoke-Api GET "/guilds/$g/members" $null $dono).Body) | Where-Object { $_.user.id -eq $voceId })
Test-Step "você volta como membro comum" ($volta.Count -eq 1 -and $volta[0].role -eq "member") "(cargo $($volta[0].role))"
Confirm-Step "'$nome' voltou na barra, com os canais e o histórico"

Write-Host ""
Write-Host "5. Saia do servidor pelo botão de sair, no app." -ForegroundColor Cyan
Read-Host "Enter depois de sair" | Out-Null
$saiu = @(@((Invoke-Api GET "/guilds/$g/members" $null $dono).Body) | Where-Object { $_.user.id -eq $voceId })
Test-Step "o servidor tirou você dos membros" ($saiu.Count -eq 0)
Confirm-Step "'$nome' saiu da barra, sem o aviso de removido"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nExpulsar no app desktop OK." -ForegroundColor Green
