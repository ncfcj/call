# Teste da issue 01 de governanca: cargos de moderador e os interruptores do dono.
#
# Passa pelo fluxo real contra o servidor rodando: a ana cria o servidor, a bia e o caio entram;
# só a ana nomeia e destitui moderadores e liga os interruptores; a bia, conectada ao WebSocket,
# recebe o GUILD_MEMBER_UPDATE. Cada passo imprime OK ou FALHOU.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-cargos.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-cargos.ps1 -Api http://127.0.0.1:3000

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$sufixo = Get-Random -Maximum 99999
Write-Host "API: $Api   (sufixo dos usuários: $sufixo)`n"

Write-Host "Usuários e servidor"
$ana = New-User "ana$sufixo"
$bia = New-User "bia$sufixo"
$caio = New-User "caio$sufixo"
$biaId = (Invoke-Api GET "/users/@me" $null $bia).Body.id
$caioId = (Invoke-Api GET "/users/@me" $null $caio).Body.id
$anaId = (Invoke-Api GET "/users/@me" $null $ana).Body.id
$guild = (Invoke-Api POST "/guilds" @{ name = "Cargos" } $ana).Body
$g = $guild.id
$convite = New-Invite $g $ana
foreach ($t in @($bia, $caio)) { Invoke-Api POST "/invites/$convite" $null $t | Out-Null }
$m = $guild.moderation
Test-Step "os interruptores nascem desligados" (
    -not $m.kick -and -not $m.timeout -and -not $m.remove_from_voice -and -not $m.restrict_channels)

function Get-Role([string]$UserId) {
    $membros = @((Invoke-Api GET "/guilds/$g/members" $null $ana).Body)
    return ($membros | Where-Object { $_.user.id -eq $UserId }).role
}
Test-Step "quem entra é membro comum" ((Get-Role $biaId) -eq "member")

Write-Host "`nWebSocket da bia"
$wsBia = Connect-Ws $bia
Receive-WsOf $wsBia "HELLO" | Out-Null
Send-Ws $wsBia @{ t = "SUBSCRIBE"; d = @{ guild_id = $g } }
Test-Step "bia se inscreve no servidor" ($null -ne (Receive-WsOf $wsBia "SUBSCRIBED"))

Write-Host "`nCargos"
$r = Invoke-Api PUT "/guilds/$g/members/$caioId/role" @{ role = "moderator" } $bia
Test-Step "bia (membro) não nomeia ninguém (403)" ($r.Status -eq 403)
$r = Invoke-Api PUT "/guilds/$g/members/$biaId/role" @{ role = "moderator" } $ana
Test-Step "ana nomeia a bia moderadora" ($r.Status -eq 200 -and $r.Body.role -eq "moderator")
$ev = Receive-WsOf $wsBia "GUILD_MEMBER_UPDATE"
Test-Step "bia recebe o GUILD_MEMBER_UPDATE" ($null -ne $ev -and $ev.d.role -eq "moderator" -and $ev.d.user_id -eq $biaId)
Test-Step "a lista de membros mostra a bia moderadora" ((Get-Role $biaId) -eq "moderator")
$r = Invoke-Api PUT "/guilds/$g/members/$caioId/role" @{ role = "moderator" } $bia
Test-Step "bia (moderadora) não nomeia o caio (403)" ($r.Status -eq 403)
$r = Invoke-Api PUT "/guilds/$g/members/$anaId/role" @{ role = "moderator" } $ana
Test-Step "o dono não tem cargo (403)" ($r.Status -eq 403)

Write-Host "`nInterruptores"
$r = Invoke-Api PATCH "/guilds/$g/moderation" @{ kick = $true } $bia
Test-Step "bia (moderadora) não muda os interruptores (403)" ($r.Status -eq 403)
$r = Invoke-Api PATCH "/guilds/$g/moderation" @{ kick = $true; restrict_channels = $true } $ana
Test-Step "ana liga expulsar e restringir canais" (
    $r.Status -eq 200 -and $r.Body.moderation.kick -and $r.Body.moderation.restrict_channels -and -not $r.Body.moderation.timeout)
$r = Invoke-Api GET "/guilds/$g" $null $caio
Test-Step "o caio vê os interruptores no servidor" ($r.Body.moderation.kick -eq $true)

Write-Host "`nDestituir"
$r = Invoke-Api PUT "/guilds/$g/members/$biaId/role" @{ role = "member" } $ana
Test-Step "ana destitui a bia" ($r.Status -eq 200 -and $r.Body.role -eq "member")
$ev = Receive-WsOf $wsBia "GUILD_MEMBER_UPDATE"
Test-Step "bia recebe o GUILD_MEMBER_UPDATE de volta a membro" ($null -ne $ev -and $ev.d.role -eq "member")
Close-Ws $wsBia

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Cargos e interruptores (governanca 01) OK." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
