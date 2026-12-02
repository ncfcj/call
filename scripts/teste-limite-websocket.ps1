# Teste funcional da issue 01 de limites: frequência dos eventos do WebSocket.
#
# Uma rajada de SUBSCRIBE acima da folga (60 de uma vez, depois 4 por segundo) recebe ERROR
# rate_limited, e a conexão continua viva: o heartbeat segue respondendo.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-limite-websocket.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-limite-websocket.ps1 -Api http://127.0.0.1:3001

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$sufixo = Get-Random -Maximum 99999
Write-Host "API: $Api   (sufixo dos usuários: $sufixo)`n"

Write-Host "Preparação"
$ana = New-User "ana$sufixo"
$g = (Invoke-Api POST "/guilds" @{ name = "Limite" } $ana).Body.id
$ws = Connect-Ws $ana
$hello = Receive-Ws $ws
Test-Step "ana conecta" ($hello.t -eq "HELLO")

Write-Host "`nUso normal"
Send-Ws $ws @{ t = "SUBSCRIBE"; d = @{ guild_id = $g } }
$ev = Receive-WsOf $ws "SUBSCRIBED"
Test-Step "um SUBSCRIBE passa" ($null -ne $ev)

Write-Host "`nRajada"
for ($i = 0; $i -lt 90; $i++) { Send-Ws $ws @{ t = "SUBSCRIBE"; d = @{ guild_id = $g } } }
$ev = Receive-WsOf $ws "ERROR" 5000
Test-Step "90 SUBSCRIBE seguidos: o servidor recusa o excesso com rate_limited" (
    $null -ne $ev -and $ev.d.code -eq "rate_limited") "($($ev | ConvertTo-Json -Compress))"
Send-Ws $ws @{ t = "HEARTBEAT" }
$ev = Receive-WsOf $ws "HEARTBEAT_ACK" 5000
Test-Step "o heartbeat continua respondendo" ($null -ne $ev)

Write-Host "`nDepois de esperar"
Start-Sleep -Seconds 2
# Descarta o que sobrou da rajada.
while ($null -ne (Receive-Ws $ws 300)) { }
Send-Ws $ws @{ t = "SUBSCRIBE"; d = @{ guild_id = $g } }
$ev = Receive-WsOf $ws "SUBSCRIBED"
Test-Step "depois de 2 s, um SUBSCRIBE volta a passar" ($null -ne $ev)
Close-Ws $ws

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Tudo certo." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
