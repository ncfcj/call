# Teste funcional da issue 01 da chamada privada: tocar, atender e a sala de voz, no servidor.
#
# Três robôs (ana, bia e teo) pela API e pelo WebSocket, sem o app. Confere as rotas
# /dms/{id}/call, os eventos CALL_RING, CALL_ACCEPTED e CALL_ENDED, e que o LiveKit aceita o
# token da sala da conversa. O passo da chamada perdida espera os 30 s de verdade.
# Cada passo imprime OK ou FALHOU.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-chamada-servidor.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-chamada-servidor.ps1 -Api http://127.0.0.1:3001

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Get-Id([string]$Token) { (Invoke-Api GET "/users/@me" $null $Token).Body.id }

# Conecta e pula o HELLO.
function Connect-Robo([string]$Token) {
    $ws = Connect-Ws $Token
    [void](Receive-WsOf $ws "HELLO")
    return $ws
}

# Próximo evento de chamada (pula presença e amizade), ou $null no prazo.
function Receive-Call($Client, [int]$TimeoutMs = 3000) {
    while ($true) {
        $ev = Receive-Ws $Client $TimeoutMs
        if ($null -eq $ev -or $ev.t -like "CALL_*") { return $ev }
    }
}

function Test-Ended([string]$Name, $Event, [string]$Reason) {
    Test-Step $Name ($Event.t -eq "CALL_ENDED" -and $Event.d.reason -eq $Reason -and $Event.d.channel_id -eq $dm) "($($Event | ConvertTo-Json -Compress -Depth 4))"
}

function Status([string]$Path, [string]$Token) { (Invoke-Api POST $Path $null $Token).Status }

$sufixo = Get-Random -Maximum 99999
Write-Host "API: $Api   (sufixo dos usuários: $sufixo)`n"

Write-Host "Preparação"
$ana = New-User "ana$sufixo"
$bia = New-User "bia$sufixo"
$teo = New-User "teo$sufixo"
$anaId = Get-Id $ana
$biaId = Get-Id $bia
[void](Invoke-Api POST "/friends/requests" @{ username = "bia$sufixo" } $ana)
[void](Invoke-Api POST "/friends/requests/$anaId/accept" $null $bia)
[void](Invoke-Api POST "/friends/requests" @{ username = "bia$sufixo" } $teo)
$teoId = Get-Id $teo
[void](Invoke-Api POST "/friends/requests/$teoId/accept" $null $bia)
$dm = (Invoke-Api POST "/dms" @{ user_id = $biaId } $ana).Body.channel_id
$dmTeo = (Invoke-Api POST "/dms" @{ user_id = $biaId } $teo).Body.channel_id
Test-Step "ana e teo são amigos da bia, cada um com a sua conversa" ($dm -and $dmTeo)
$call = "/dms/$dm/call"
$token = "/channels/$dm/voice/token"

Write-Host "`nQuem não é da conversa"
Test-Step "teo não liga na conversa da ana com a bia (404)" ((Status $call $teo) -eq 404)

Write-Host "`nLigar com a bia offline e ela conectar enquanto toca"
$a = Connect-Robo $ana
$t = Connect-Robo $teo
Test-Step "ana liga (204)" ((Status $call $ana) -eq 204)
$ev = Receive-Call $a
Test-Step "ana recebe o CALL_RING da própria ligação" ($ev.t -eq "CALL_RING" -and $ev.d.caller.id -eq $anaId)
$b = Connect-Robo $bia
$ev = Receive-Call $b
Test-Step "bia conecta e recebe o CALL_RING logo depois do HELLO" ($ev.t -eq "CALL_RING" -and $ev.d.channel_id -eq $dm -and $ev.d.caller.id -eq $anaId) "($($ev | ConvertTo-Json -Compress -Depth 4))"
Test-Step "sem atender, ninguém pega o token da sala (403)" ((Status $token $ana) -eq 403)

Write-Host "`nAtender e a sala de voz"
Test-Step "ana não atende a própria ligação (409)" ((Status "$call/accept" $ana) -eq 409)
Test-Step "bia atende (204)" ((Status "$call/accept" $bia) -eq 204)
Test-Step "ana recebe o CALL_ACCEPTED" ((Receive-Call $a).t -eq "CALL_ACCEPTED")
Test-Step "bia recebe o CALL_ACCEPTED" ((Receive-Call $b).t -eq "CALL_ACCEPTED")
$ta = Invoke-Api POST $token $null $ana
$tb = Invoke-Api POST $token $null $bia
Test-Step "os dois pegam o token da sala" ($ta.Status -eq 200 -and $tb.Status -eq 200)
Test-Step "teo não pega o token da sala (404)" ((Status $token $teo) -eq 404)
$http = $ta.Body.url -replace '^ws', 'http'
try {
    $v = Invoke-WebRequest -UseBasicParsing "$http/rtc/validate?access_token=$($ta.Body.token)"
    Test-Step "o LiveKit aceita o token da sala da conversa" ($v.StatusCode -eq 200)
} catch {
    Test-Step "o LiveKit aceita o token da sala da conversa" $false "($($_.Exception.Message))"
}
Test-Step "ligar de novo com a chamada em andamento (409)" ((Status $call $ana) -eq 409)
Test-Step "bia desliga (204)" ((Status "$call/end" $bia) -eq 204)
Test-Ended "ana recebe CALL_ENDED hung_up" (Receive-Call $a) "hung_up"
Test-Ended "bia recebe CALL_ENDED hung_up" (Receive-Call $b) "hung_up"
Test-Step "depois de desligar, o token da sala volta a dar 403" ((Status $token $ana) -eq 403)

Write-Host "`nRecusar e cancelar"
[void](Status $call $ana); [void](Receive-Call $a); [void](Receive-Call $b)
Test-Step "ana não recusa a própria ligação (409)" ((Status "$call/decline" $ana) -eq 409)
Test-Step "bia recusa (204)" ((Status "$call/decline" $bia) -eq 204)
Test-Ended "ana recebe CALL_ENDED declined" (Receive-Call $a) "declined"
Test-Ended "bia recebe CALL_ENDED declined" (Receive-Call $b) "declined"
[void](Status $call $ana); [void](Receive-Call $a); [void](Receive-Call $b)
Test-Step "ana desliga antes de atenderem (204)" ((Status "$call/end" $ana) -eq 204)
Test-Ended "ana recebe CALL_ENDED cancelled" (Receive-Call $a) "cancelled"
Test-Ended "bia recebe CALL_ENDED cancelled" (Receive-Call $b) "cancelled"

Write-Host "`nLigações cruzadas"
[void](Status $call $ana); [void](Receive-Call $a); [void](Receive-Call $b)
Test-Step "bia liga de volta enquanto toca (204)" ((Status $call $bia) -eq 204)
Test-Step "ana recebe o CALL_ACCEPTED" ((Receive-Call $a).t -eq "CALL_ACCEPTED")
Test-Step "bia recebe o CALL_ACCEPTED" ((Receive-Call $b).t -eq "CALL_ACCEPTED")

Write-Host "`nUma chamada por pessoa"
Test-Step "teo liga para a bia, que está em chamada (409)" ((Status "/dms/$dmTeo/call" $teo) -eq 409)
[void](Status "$call/end" $ana); [void](Receive-Call $a); [void](Receive-Call $b)

Write-Host "`nSem resposta (espera 30 s)"
[void](Status $call $ana); [void](Receive-Call $a); [void](Receive-Call $b)
$ev = Receive-Call $a 35000
Test-Ended "ana recebe CALL_ENDED missed" $ev "missed"
Test-Ended "bia recebe CALL_ENDED missed" (Receive-Call $b) "missed"
Test-Step "atender depois disso não acha a chamada (404)" ((Status "$call/accept" $bia) -eq 404)

Write-Host "`nDesfazer a amizade em chamada"
[void](Status $call $ana); [void](Receive-Call $a); [void](Receive-Call $b)
[void](Status "$call/accept" $bia); [void](Receive-Call $a); [void](Receive-Call $b)
$r = Invoke-Api DELETE "/friends/$anaId" $null $bia
Test-Step "bia desfaz a amizade (204)" ($r.Status -eq 204)
Test-Ended "ana recebe CALL_ENDED hung_up" (Receive-Call $a) "hung_up"
Test-Ended "bia recebe CALL_ENDED hung_up" (Receive-Call $b) "hung_up"
Test-Step "ana, agora ex-amiga, não liga (403)" ((Status $call $ana) -eq 403)

Write-Host "`nTerceiro"
Test-Step "nenhum evento de chamada chegou ao teo" ($null -eq (Receive-Call $t 500))
Close-Ws $a; Close-Ws $b; Close-Ws $t

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Tudo certo." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
