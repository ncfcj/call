# Teste dos ajustes da chamada privada no app desktop, só com o que ainda não foi aprovado: o pedido
# enviado com o X no lugar de "Remover", o nome comprido que não passa por cima dos botões, a coluna
# que se arrasta para os lados (de 240 px a 35% da janela) e o nome cortado também na lista de amigos.
# O teste completo da chamada é o scripts\teste-desktop-chamada-privada.ps1.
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
$longo = "aaaaaaaabbbbbbbbbbbbbb$sufixo"
$bia = "bia$sufixo"
New-User $longo | Out-Null
New-User $bia | Out-Null

Write-Host "1. O pedido enviado." -ForegroundColor Cyan
$eu = (Read-Host "No app, entre com a sua conta e abra Amigos. Qual é o seu nome de usuário (o do login)").Trim().ToLower()
Write-Host "   Clique no + ao lado de Amigos e peça amizade para $bia."
Read-Host "Enter quando tiver pedido" | Out-Null
Confirm-Step "em 'ENVIADOS', na mesma linha do nome da $bia, à direita, há só o X branco no fundo vermelho, sem 'Aguardando resposta'"
Confirm-Step "passando o mouse no X, a dica diz 'Remover'"
Write-Host "   Clique no X."
Read-Host "Enter quando tiver clicado" | Out-Null
Confirm-Step "o pedido para $bia sumiu da coluna"

Write-Host ""
Write-Host "2. O nome comprido nos RECEBIDOS." -ForegroundColor Cyan
$r = Invoke-Api POST "/friends/requests" @{ username = $eu } (Get-Token $longo)
Test-Step "a $longo pede amizade (201)" ($r.Status -eq 201) "(status $($r.Status): $($r.Body.message))"
Confirm-Step "o nome e o @usuário ocupam o espaço até os dois botões e só aí terminam em '...', sem passar por cima deles nem deixar sobra grande"

Write-Host ""
Write-Host "3. A coluna arrasta para os lados." -ForegroundColor Cyan
Write-Host "   Ponha o mouse na borda direita da coluna (entre ela e a área do meio)."
Confirm-Step "o cursor virou a seta dupla para os lados"
Write-Host "   Arraste a borda para a direita o máximo que der."
Confirm-Step "a coluna parou de crescer por volta de um terço da janela, e o nome do pedido mostra mais letras (ou inteiro)"
Write-Host "   Arraste a borda para a esquerda o máximo que der."
Confirm-Step "a coluna parou no tamanho de antes, sem ficar mais estreita"
Write-Host "   Maximize a janela e arraste de novo para a direita."
Confirm-Step "a coluna vai mais longe que antes (35% da janela maior)"
Write-Host "   Volte a janela ao tamanho normal."
Confirm-Step "a coluna encolheu junto, sem passar de um terço da janela"

Write-Host ""
Write-Host "4. O nome cortado na lista de amigos." -ForegroundColor Cyan
Write-Host "   Arraste a coluna de volta ao mínimo e aceite o pedido (a pessoa com + verde)."
Read-Host "Enter quando tiver aceitado" | Out-Null
Confirm-Step "em 'MENSAGENS DIRETAS', o nome aparece numa linha só, indo até perto da borda da coluna e terminando em '...', sem sair dela"
Confirm-Step "passando o mouse no nome, a dica mostra '$longo' inteiro"
Write-Host "   Arraste a coluna para a direita."
Confirm-Step "o nome mostra mais letras conforme a coluna cresce"

Write-Host ""
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
