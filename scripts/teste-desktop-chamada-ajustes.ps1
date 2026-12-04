# Teste dos ajustes da chamada privada no app desktop, só com o que ainda não foi aprovado: no pedido
# de amizade recebido, os botões em ícone na frente do nome, e o nome comprido cortado com "...",
# inteiro ao passar o mouse. O teste completo da chamada é o scripts\teste-desktop-chamada-privada.ps1.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-chamada-ajustes.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-chamada-ajustes.ps1 -Api http://127.0.0.1:3001

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

# O token da lu, guardado por 10 minutos (o login tem limite por IP).
$script:tokens = @{}
function Get-Token([string]$Nome) {
    $guardado = $script:tokens[$Nome]
    if ($guardado -and $guardado.Ate -gt (Get-Date)) { return $guardado.Token }
    $r = Invoke-Api POST "/auth/login" @{ username = $Nome; password = "senha-forte-1" }
    if ($r.Status -ne 200) { throw "login do $Nome falhou (status $($r.Status))" }
    $script:tokens[$Nome] = @{ Token = $r.Body.access_token; Ate = (Get-Date).AddMinutes(10) }
    $r.Body.access_token
}

# A robô conecta o WebSocket para ver os eventos da chamada. Ela não manda heartbeat: cada passo
# abre e fecha a sua conexão antes de o servidor derrubá-la (60 s).
function Connect-Robo {
    $ws = Connect-Ws (Get-Token $lu)
    [void](Receive-WsOf $ws "HELLO")
    # A robô fica conectada enquanto você responde: sem heartbeat, o servidor a derruba em 60 s.
    Start-KeepAlive $ws
    $ws
}

# Próximo evento de chamada que a lu recebe (pula presença e amizade), ou $null no prazo.
function Receive-Call($Client, [int]$TimeoutMs = 3000) {
    while ($true) {
        $ev = Receive-Ws $Client $TimeoutMs
        if ($null -eq $ev -or $ev.t -like "CALL_*") { return $ev }
    }
}

function Call-Api([string]$Acao) {
    (Invoke-Api POST "/dms/$dm/call$Acao" $null (Get-Token $lu)).Status
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
$versao = (Select-String -Path "$PSScriptRoot\..\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
if ($health.Body.version -ne $versao) {
    throw "O servidor em $Api é a v$($health.Body.version), e este teste é da v$versao. Pare o servidor e rode de novo: cargo run -p call-server"
}
Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
$env:CALL_API_URL = $Api
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

$sufixo = Get-Random -Maximum 99999
$ana = "ana$sufixo"
$longo = "aaaaaaaabbbbbbbbbbbbbb$sufixo"
New-User $ana | Out-Null
New-User $longo | Out-Null

Write-Host "1. Os botões em ícone." -ForegroundColor Cyan
$eu = (Read-Host "No app, entre com a sua conta e abra Amigos. Qual é o seu nome de usuário (o do login)").Trim().ToLower()
$r = Invoke-Api POST "/friends/requests" @{ username = $eu } (Get-Token $ana)
Test-Step "a $ana pede amizade (201)" ($r.Status -eq 201) "(status $($r.Status): $($r.Body.message))"
Confirm-Step "em 'RECEBIDOS', na mesma linha do nome da $ana, à direita, há dois botões quadrados: a pessoa com + branca no fundo verde e o X branco no fundo vermelho, sem texto"
Confirm-Step "passando o mouse, o verde diz 'Aceitar' e o vermelho 'Recusar'"
Write-Host "   Clique no X vermelho."
Read-Host "Enter quando tiver clicado" | Out-Null
Confirm-Step "o pedido da $ana sumiu da coluna"

Write-Host ""
Write-Host "2. O nome comprido." -ForegroundColor Cyan
$r = Invoke-Api POST "/friends/requests" @{ username = $eu } (Get-Token $longo)
Test-Step "a $longo pede amizade (201)" ($r.Status -eq 201) "(status $($r.Status): $($r.Body.message))"
Confirm-Step "o nome aparece numa linha só, como 'aaaaaaaabbbbbb...', sem quebrar e sem empurrar os botões para fora"
Confirm-Step "passando o mouse no nome, a dica mostra '$longo' inteiro"
Write-Host "   Clique na pessoa com + verde."
Read-Host "Enter quando tiver clicado" | Out-Null
Confirm-Step "o pedido sumiu dos RECEBIDOS e '$longo' entrou em MENSAGENS DIRETAS"

Write-Host ""
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
