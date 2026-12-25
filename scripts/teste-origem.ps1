# Teste da origem das chamadas: a API só atende os apps, que não mandam o header Origin. Um site aberto
# no navegador manda, e é recusado.
#
# Cada passo imprime OK ou FALHOU.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-origem.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-origem.ps1 -Api http://127.0.0.1:3000

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

# POST /auth/logout com um Origin escolhido (ou sem ele), devolvendo só o status.
function Get-Status([string]$Origin) {
    $req = [System.Net.HttpWebRequest]::Create("$Api/auth/logout")
    $req.Method = "POST"
    $req.ContentLength = 0
    if ($Origin) { $req.Headers.Add("Origin", $Origin) }
    try { $res = $req.GetResponse() } catch [System.Net.WebException] {
        $res = $_.Exception.Response
        if ($null -eq $res) { throw "API fora do ar em $Api. Rode: cargo run -p call-server" }
    }
    $status = [int]$res.StatusCode
    $res.Close()
    return $status
}

Write-Host "API: $Api`n"

Write-Host "Quem passa"
$s = Get-Status $null
Test-Step "sem Origin, como os apps ($s)" ($s -lt 400)

Write-Host "`nQuem não passa"
foreach ($o in @("https://site-malicioso.example", "null", "http://localhost:8080")) {
    $s = Get-Status $o
    Test-Step "Origin $o recebe 403 ($s)" ($s -eq 403)
}

Write-Host "`nWebSocket"
$token = New-User "origem$(Get-Random -Maximum 99999)"
$ticket = (Invoke-Api POST "/ws/ticket" $null $token).Body.ticket
$req = [System.Net.HttpWebRequest]::Create("$Api/ws?ticket=$ticket")
$req.Headers.Add("Origin", "https://site-malicioso.example")
try { $res = $req.GetResponse() } catch [System.Net.WebException] { $res = $_.Exception.Response }
Test-Step "upgrade do WebSocket com origem estranha recebe 403" ([int]$res.StatusCode -eq 403)
$res.Close()

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Origem das chamadas OK." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
