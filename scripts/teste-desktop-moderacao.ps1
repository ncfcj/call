# Teste da issue 05 de governanca no app desktop: menus de moderação, selo de cargo, aba
# Moderação e o seu próprio timeout.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-moderacao.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-moderacao.ps1 -Api http://127.0.0.1:3001
#
# Três contas: você (no app) e dois robôs, a bia e o caio.
# Parte 1: você é o dono. Cria um servidor no app, os robôs entram, e você nomeia a bia
# moderadora, liga um interruptor, dá e tira o timeout do caio e o expulsa.
# Parte 2: você é membro. Um robô dono te dá timeout na chamada, tira, te nomeia moderador e te
# remove da chamada.
# Em cada passo, o script confere a API e pergunta o que você viu.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

# O membro `$Id` como `$Token` o vê em GET /guilds/{id}/members. Chame com @(Get-Membro ...):
# o return desmonta a lista de um item só, e o .Count de um objeto solto é vazio no PS 5.1.
function Get-Membro($Token, $Guild, $Id) {
    return @(@((Invoke-Api GET "/guilds/$Guild/members" $null $Token).Body) | Where-Object { $_.user.id -eq $Id })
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
$bia = New-User "bia$sufixo"
$caio = New-User "caio$sufixo"
$biaId = (Invoke-Api GET "/users/@me" $null $bia).Body.id
$caioId = (Invoke-Api GET "/users/@me" $null $caio).Body.id

Write-Host "Parte 1: você é o dono" -ForegroundColor Cyan
Write-Host "1. No app, entre com a sua conta e crie um servidor (o + na barra)."
Write-Host "   Depois, clique em 'Convite', escolha 'Com prazo' e 'Sem limite', gere e copie o código."
$codigo = Read-Host "Cole o código do convite"
$guild = (Invoke-Api POST "/invites/$($codigo.Trim())" $null $bia).Body
$g = $guild.id
Invoke-Api POST "/invites/$($codigo.Trim())" $null $caio | Out-Null
Test-Step "a bia e o caio entraram em '$($guild.name)'" (@(Get-Membro $bia $g $caioId).Count -eq 1)
# Os robôs não abrem WebSocket e entrar não gera evento: só recarregando a lista eles aparecem.
Write-Host "   Clique no ícone do servidor na barra da esquerda para recarregar a lista de membros."
Confirm-Step "bia$sufixo e caio$sufixo aparecem na lista de membros, e você com o selo 'dono'"

Write-Host ""
Write-Host "2. Botão direito na bia$sufixo > 'Nomear moderador'." -ForegroundColor Cyan
Read-Host "Enter depois de nomear" | Out-Null
Test-Step "a bia é moderadora na API" (@(Get-Membro $bia $g $biaId)[0].role -eq "moderator")
Confirm-Step "a bia$sufixo ganhou o selo 'moderador' na lista"

Write-Host ""
Write-Host "3. Engrenagem > aba 'Moderação': ligue 'Dar timeout'." -ForegroundColor Cyan
Read-Host "Enter depois de ligar" | Out-Null
Test-Step "o interruptor de timeout ligou na API" ((Invoke-Api GET "/guilds/$g" $null $bia).Body.moderation.timeout -eq $true)
Confirm-Step "a aba mostra a bia$sufixo em MODERADORES"
$r = Invoke-Api PUT "/guilds/$g/members/$caioId/timeout" @{ duration = "5m" } $bia
Test-Step "com o interruptor, a bia dá timeout no caio (200)" ($r.Status -eq 200) "(status $($r.Status))"
Write-Host "   Feche as Configurações."
Confirm-Step "o caio$sufixo ficou cinza, com 'timeout até HH:MM' (a bia deu o timeout)"
Invoke-Api DELETE "/guilds/$g/members/$caioId/timeout" $null $bia | Out-Null
Confirm-Step "o caio$sufixo voltou ao normal (a bia tirou)"

Write-Host ""
Write-Host "4. Botão direito no caio$sufixo > 'Dar timeout' > '5 minutos'." -ForegroundColor Cyan
Read-Host "Enter depois de dar o timeout" | Out-Null
$ate = @(Get-Membro $bia $g $caioId)[0].timeout_until
Test-Step "o caio está de timeout na API" ($null -ne $ate) "(até $ate)"
Confirm-Step "o caio$sufixo está cinza, com 'timeout até HH:MM' daqui a 5 minutos"
Write-Host "   Botão direito no caio$sufixo de novo > 'Tirar timeout'."
Read-Host "Enter depois de tirar" | Out-Null
Test-Step "o timeout do caio saiu na API" ($null -eq @(Get-Membro $bia $g $caioId)[0].timeout_until)
Confirm-Step "o caio$sufixo voltou ao normal na lista"

Write-Host ""
Write-Host "5. Botão direito no caio$sufixo > 'Expulsar'. Primeiro clique em 'Cancelar'; depois repita e confirme." -ForegroundColor Cyan
Read-Host "Enter depois de expulsar" | Out-Null
Test-Step "o caio saiu do servidor na API" (@(Get-Membro $bia $g $caioId).Count -eq 0)
Confirm-Step "o 'Cancelar' não expulsou, e o 'Expulsar' tirou o caio$sufixo da lista"
Confirm-Step "botão direito em você mesmo não abre menu"

Write-Host ""
Write-Host "Parte 2: você é membro" -ForegroundColor Cyan
$dono = New-User "dono$sufixo"
$donoId = (Invoke-Api GET "/users/@me" $null $dono).Body.id
$nome = "Moderação $sufixo"
$outro = (Invoke-Api POST "/guilds" @{ name = $nome } $dono).Body
$o = $outro.id
$convite = New-Invite $o $dono
Write-Host "6. No app, entre no servidor pelo convite e depois no canal de voz dele:"
Write-Host "   $convite" -ForegroundColor Yellow
Read-Host "Enter quando estiver na chamada" | Out-Null
$voce = @(@((Invoke-Api GET "/guilds/$o/members" $null $dono).Body) | Where-Object { $_.user.id -ne $donoId })
if ($voce.Count -ne 1) { throw "Esperava você entre os membros de '$nome'; achei $($voce.Count) pessoa(s) além do dono." }
$voceId = $voce[0].user.id
Confirm-Step "botão direito no dono$sufixo não abre menu (membro não modera)"

Write-Host ""
Write-Host "7. O dono te dá 5 minutos de timeout. Olhe o app." -ForegroundColor Cyan
Read-Host "Enter para o timeout" | Out-Null
$r = Invoke-Api PUT "/guilds/$o/members/$voceId/timeout" @{ duration = "5m" } $dono
Test-Step "o dono te dá timeout (200)" ($r.Status -eq 200) "(status $($r.Status))"
Confirm-Step "você saiu da chamada"
Confirm-Step "a caixa de mensagem está desligada com 'Você está de timeout até HH:MM'"
Confirm-Step "o canal de voz não deixa entrar (o aviso dele fala do timeout)"
Confirm-Step "você aparece cinza na lista, com 'timeout até'"

Write-Host ""
Write-Host "8. O dono tira o timeout e te nomeia moderador." -ForegroundColor Cyan
Read-Host "Enter para seguir" | Out-Null
Invoke-Api DELETE "/guilds/$o/members/$voceId/timeout" $null $dono | Out-Null
$r = Invoke-Api PUT "/guilds/$o/members/$voceId/role" @{ role = "moderator" } $dono
Test-Step "o dono te nomeia moderador (200)" ($r.Status -eq 200) "(status $($r.Status))"
Confirm-Step "a caixa de mensagem voltou e você tem o selo 'moderador'"

Write-Host ""
Write-Host "9. Entre de novo no canal de voz. O dono vai te remover da chamada." -ForegroundColor Cyan
Read-Host "Enter quando estiver na chamada" | Out-Null
$voz = (@(@((Invoke-Api GET "/guilds/$o/channels" $null $dono).Body) | Where-Object { $_.kind -eq "voice" }))[0].id
$r = Invoke-Api DELETE "/channels/$voz/voice/participants/$voceId" $null $dono
Test-Step "o dono te remove da chamada (204)" ($r.Status -eq 204) "(status $($r.Status))"
Confirm-Step "você saiu da chamada e pode entrar de novo"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nModeração no app desktop (governanca 05) OK." -ForegroundColor Green
