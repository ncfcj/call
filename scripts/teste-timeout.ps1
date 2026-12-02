# Teste da issue 03 de governanca: timeout com prazo e remover da chamada.
#
# Passa pelo fluxo real contra o servidor rodando: a ana cria o servidor, a bia e o caio entram;
# a bia vira moderadora; sem o interruptor ela não dá timeout, com ele dá timeout no caio, que
# continua lendo mas não escreve nem pega o token de voz; a ana tira o timeout antes do prazo e,
# com o interruptor, a bia tira o caio da chamada. Cada passo imprime OK ou FALHOU.
# O prazo vencendo sozinho fica nos testes de integração (ali o relógio do banco é adiantado).
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-timeout.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-timeout.ps1 -Api http://127.0.0.1:3000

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
$guild = (Invoke-Api POST "/guilds" @{ name = "Timeout" } $ana).Body
$g = $guild.id
$convite = New-Invite $g $ana
foreach ($t in @($bia, $caio)) { Invoke-Api POST "/invites/$convite" $null $t | Out-Null }
$canais = @((Invoke-Api GET "/guilds/$g/channels" $null $ana).Body)
$texto = ($canais | Where-Object { $_.kind -eq "text" })[0].id
$voz = ($canais | Where-Object { $_.kind -eq "voice" })[0].id
Invoke-Api PUT "/guilds/$g/members/$biaId/role" @{ role = "moderator" } $ana | Out-Null

$wsAna = Connect-Ws $ana
Receive-WsOf $wsAna "HELLO" | Out-Null
Send-Ws $wsAna @{ t = "SUBSCRIBE"; d = @{ guild_id = $g } }
Receive-WsOf $wsAna "SUBSCRIBED" | Out-Null

Write-Host "`nPermissões"
$r = Invoke-Api PUT "/guilds/$g/members/$caioId/timeout" @{ duration = "5m" } $bia
Test-Step "bia (moderadora, sem o interruptor) não dá timeout (403)" ($r.Status -eq 403)
Invoke-Api PATCH "/guilds/$g/moderation" @{ timeout = $true; remove_from_voice = $true } $ana | Out-Null
$r = Invoke-Api PUT "/guilds/$g/members/$anaId/timeout" @{ duration = "5m" } $bia
Test-Step "bia não dá timeout no dono (403)" ($r.Status -eq 403)
$r = Invoke-Api PUT "/guilds/$g/members/$caioId/timeout" @{ duration = "2h" } $bia
Test-Step "prazo fora da lista é recusado (422)" ($r.Status -eq 422)

Write-Host "`nTimeout"
$r = Invoke-Api PUT "/guilds/$g/members/$caioId/timeout" @{ duration = "5m" } $bia
Test-Step "bia dá timeout de 5 min no caio (200)" ($r.Status -eq 200 -and $null -ne $r.Body.timeout_until)
$ev = Receive-WsOf $wsAna "GUILD_MEMBER_UPDATE"
Test-Step "ana recebe o GUILD_MEMBER_UPDATE com o prazo" ($null -ne $ev -and $ev.d.user_id -eq $caioId -and $null -ne $ev.d.timeout_until)
$r = Invoke-Api POST "/channels/$texto/messages" @{ content = "posso falar?" } $caio
Test-Step "caio não manda mensagem (403, com o prazo)" ($r.Status -eq 403 -and $r.Body.message -like "*timeout até*") "($($r.Status) $($r.Body.message))"
$r = Invoke-Api POST "/channels/$voz/voice/token" $null $caio
Test-Step "caio não pega o token de voz (403)" ($r.Status -eq 403)
$r = Invoke-Api GET "/channels/$texto/messages" $null $caio
Test-Step "caio continua lendo o histórico (200)" ($r.Status -eq 200)

Write-Host "`nTirar antes do prazo"
$r = Invoke-Api DELETE "/guilds/$g/members/$caioId/timeout" $null $ana
Test-Step "ana tira o timeout (200, sem prazo)" ($r.Status -eq 200 -and $null -eq $r.Body.timeout_until)
$r = Invoke-Api POST "/channels/$texto/messages" @{ content = "voltei" } $caio
Test-Step "caio volta a mandar mensagem (201)" ($r.Status -eq 201)

Write-Host "`nRemover da chamada"
$r = Invoke-Api DELETE "/channels/$voz/voice/participants/$anaId" $null $bia
Test-Step "bia não tira o dono da chamada (403)" ($r.Status -eq 403)
$r = Invoke-Api DELETE "/channels/$texto/voice/participants/$caioId" $null $bia
Test-Step "canal de texto não tem chamada (422)" ($r.Status -eq 422)
$r = Invoke-Api DELETE "/channels/$voz/voice/participants/$caioId" $null $bia
Test-Step "bia tira o caio da chamada, pelo LiveKit (204)" ($r.Status -eq 204) "(status $($r.Status): o LiveKit do docker compose está rodando?)"
$r = Invoke-Api POST "/channels/$voz/voice/token" $null $caio
Test-Step "caio pode entrar de novo (token 200)" ($r.Status -eq 200)
Close-Ws $wsAna

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Timeout e remover da chamada (governanca 03) OK." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
