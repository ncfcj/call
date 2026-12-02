# Teste da issue 02 de governanca: expulsar do servidor.
#
# Passa pelo fluxo real contra o servidor rodando: a ana cria o servidor, a bia e o caio entram;
# a bia vira moderadora; sem o interruptor ela não expulsa, com ele expulsa o caio, que recebe o
# GUILD_MEMBER_REMOVE e perde o acesso sem reconectar; o convite traz o caio de volta como membro.
# Cada passo imprime OK ou FALHOU.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-expulsar.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-expulsar.ps1 -Api http://127.0.0.1:3000

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$sufixo = Get-Random -Maximum 99999
Write-Host "API: $Api   (sufixo dos usuários: $sufixo)`n"

Write-Host "Usuários e servidor"
$ana = New-User "ana$sufixo"
$bia = New-User "bia$sufixo"
$caio = New-User "caio$sufixo"
$anaId = (Invoke-Api GET "/users/@me" $null $ana).Body.id
$biaId = (Invoke-Api GET "/users/@me" $null $bia).Body.id
$caioId = (Invoke-Api GET "/users/@me" $null $caio).Body.id
$guild = (Invoke-Api POST "/guilds" @{ name = "Expulsar" } $ana).Body
$g = $guild.id
$convite = New-Invite $g $ana
foreach ($t in @($bia, $caio)) { Invoke-Api POST "/invites/$convite" $null $t | Out-Null }
$texto = (@((Invoke-Api GET "/guilds/$g/channels" $null $ana).Body) | Where-Object { $_.kind -eq "text" })[0].id
Invoke-Api PUT "/guilds/$g/members/$biaId/role" @{ role = "moderator" } $ana | Out-Null

function Test-Member([string]$UserId) {
    $membros = @((Invoke-Api GET "/guilds/$g/members" $null $ana).Body)
    return $null -ne ($membros | Where-Object { $_.user.id -eq $UserId })
}

Write-Host "`nWebSockets"
$wsAna = Connect-Ws $ana
$wsCaio = Connect-Ws $caio
foreach ($ws in @($wsAna, $wsCaio)) {
    Receive-WsOf $ws "HELLO" | Out-Null
    Send-Ws $ws @{ t = "SUBSCRIBE"; d = @{ guild_id = $g } }
    Receive-WsOf $ws "SUBSCRIBED" | Out-Null
}
Test-Step "ana e caio inscritos no servidor" $true

Write-Host "`nPermissões"
$r = Invoke-Api DELETE "/guilds/$g/members/$caioId" $null $bia
Test-Step "bia (moderadora, sem o interruptor) não expulsa (403)" ($r.Status -eq 403)
Invoke-Api PATCH "/guilds/$g/moderation" @{ kick = $true } $ana | Out-Null
$r = Invoke-Api DELETE "/guilds/$g/members/$anaId" $null $bia
Test-Step "bia não expulsa o dono (403)" ($r.Status -eq 403)
$r = Invoke-Api DELETE "/guilds/$g/members/$biaId" $null $caio
Test-Step "caio (membro) não expulsa ninguém (403)" ($r.Status -eq 403)

Write-Host "`nExpulsar"
$r = Invoke-Api DELETE "/guilds/$g/members/$caioId" $null $bia
Test-Step "bia expulsa o caio (204)" ($r.Status -eq 204)
$ev = Receive-WsOf $wsCaio "GUILD_MEMBER_REMOVE"
Test-Step "caio recebe o GUILD_MEMBER_REMOVE" ($null -ne $ev -and $ev.d.user_id -eq $caioId -and $ev.d.guild_id -eq $g)
$ev = Receive-WsOf $wsAna "GUILD_MEMBER_REMOVE"
Test-Step "ana também recebe o GUILD_MEMBER_REMOVE" ($null -ne $ev -and $ev.d.user_id -eq $caioId)
Test-Step "caio some da lista de membros" (-not (Test-Member $caioId))
$r = Invoke-Api GET "/channels/$texto/messages" $null $caio
Test-Step "caio não lê mais o histórico (404)" ($r.Status -eq 404)
Invoke-Api POST "/channels/$texto/messages" @{ content = "depois da expulsão" } $ana | Out-Null
$ev = Receive-WsOf $wsCaio "MESSAGE_CREATE" 1500
Test-Step "o WebSocket do caio não recebe mais mensagens do servidor" ($null -eq $ev)

Write-Host "`nVolta"
$r = Invoke-Api POST "/invites/$convite" $null $caio
Test-Step "o convite traz o caio de volta" ($r.Status -eq 200 -and (Test-Member $caioId))
$membros = @((Invoke-Api GET "/guilds/$g/members" $null $ana).Body)
Test-Step "caio volta como membro comum" (($membros | Where-Object { $_.user.id -eq $caioId }).role -eq "member")
Close-Ws $wsAna
Close-Ws $wsCaio

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Expulsar (governanca 02) OK." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
