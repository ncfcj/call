# Teste dos ajustes da chamada privada no app desktop, só com o que ainda não foi aprovado: o pedido
# enviado com o X, o nome comprido medido, a coluna que se arrasta para os lados, a faixa da chamada
# que se arrasta para cima e para baixo (60% da janela de início) e o volume da outra pessoa no
# botão direito, e os atalhos para a voz (o telefone verde da barra e o painel de voz). O teste
# completo da chamada é o scripts\teste-desktop-chamada-privada.ps1.
#
# O volume precisa de alguém de verdade na chamada (a robô não entra na sala de voz): no passo 6,
# ligue para um amigo em outro computador. Sem ninguém, responda "n" e anote.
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
$lu = "lu$sufixo"
New-User $longo | Out-Null
New-User $bia | Out-Null
New-User $lu | Out-Null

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
Write-Host "5. A faixa da chamada arrasta para cima e para baixo." -ForegroundColor Cyan
$r = Invoke-Api POST "/friends/requests" @{ username = $eu } (Get-Token $lu)
Test-Step "a $lu pede amizade (201)" ($r.Status -eq 201) "(status $($r.Status): $($r.Body.message))"
Write-Host "   Aceite o pedido da $lu e abra a conversa com ela, em 'MENSAGENS DIRETAS'."
Read-Host "Enter quando a conversa com a $lu estiver aberta" | Out-Null
$amigos = @((Invoke-Api GET "/friends" $null (Get-Token $lu)).Body | Where-Object { $_.relation -eq "friend" })
$euId = ($amigos | Where-Object { $_.user.username -eq $eu }).user.id
$dm = (Invoke-Api POST "/dms" @{ user_id = $euId } (Get-Token $lu)).Body.channel_id
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Write-Host "   Clique em Atender."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe CALL_ACCEPTED" ($ev.t -eq "CALL_ACCEPTED") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Confirm-Step "a faixa escura da chamada ocupa mais ou menos 60% da altura, com os blocos e os botões no meio dela"
Write-Host "   Ponha o mouse na borda de baixo da faixa, logo acima das mensagens."
Confirm-Step "o cursor virou a seta dupla para cima e para baixo"
Write-Host "   Arraste a borda para cima o máximo que der."
Confirm-Step "a faixa parou num tamanho em que os blocos e os botões ainda cabem inteiros"
Write-Host "   Arraste a borda para baixo o máximo que der."
Confirm-Step "a faixa parou deixando lugar para as mensagens e o campo de mensagem"
Write-Host "   Abra outra conversa ou Amigos e volte para a da $lu."
Confirm-Step "a faixa manteve a altura que você deixou"
Write-Host "   Clique com o botão direito no bloco da $lu."
Confirm-Step "nada abriu (a $lu é uma robô e não está na sala de voz, então não há volume para mudar)"
Test-Step "a lu desliga (204)" ((Call-Api "/end") -eq 204)
Close-Ws $ws

Write-Host ""
Write-Host "6. O volume da outra pessoa, com um amigo de verdade." -ForegroundColor Cyan
Write-Host "   Ligue para um amigo em outro computador e espere ele atender e conectar a voz."
Write-Host "   Clique com o botão direito na foto (no bloco) dele, na faixa da chamada."
Confirm-Step "abriu o menu com o nome dele, 'VOLUME DO USUÁRIO' e o slider em 100%, como na voz dos servidores"
Write-Host "   Peça para ele falar e arraste o slider para 30%."
Confirm-Step "a voz dele ficou mais baixa, e o número mudou para 30%"
Write-Host "   Feche o menu, desligue e ligue de novo; abra o menu dele outra vez."
Confirm-Step "o volume continua em 30%"
Write-Host "   Volte o slider para 100% e desligue."

Write-Host ""
Write-Host "7. Os atalhos para a voz." -ForegroundColor Cyan
Confirm-Step "na barra da esquerda, há uma linha separando o botão de Amigos dos servidores"
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Write-Host "   Clique em Atender e, depois, num servidor da barra da esquerda."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe CALL_ACCEPTED" ($ev.t -eq "CALL_ACCEPTED") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Confirm-Step "embaixo do botão de Amigos, antes da linha, apareceu um botão verde com o telefone (passe o mouse: 'Ir para a chamada')"
Write-Host "   Clique no telefone verde."
Confirm-Step "abriu direto a página da chamada com a $lu"
Write-Host "   Clique num servidor de novo e, depois, em 'Voz conectada' / 'Em chamada com $lu', no painel de baixo da coluna."
Confirm-Step "o painel acende ao passar o mouse (dica 'Ir para a chamada') e o clique abriu a página da chamada"
Test-Step "a lu desliga (204)" ((Call-Api "/end") -eq 204)
Close-Ws $ws
Confirm-Step "o telefone verde sumiu da barra"
Write-Host "   Entre num canal de voz de um dos seus servidores e abra Amigos."
Read-Host "Enter quando estiver em Amigos, com a voz conectada" | Out-Null
Write-Host "   Clique em 'Voz conectada', no painel de baixo da coluna."
Confirm-Step "voltou para o servidor do canal de voz (dica 'Ir para o servidor')"
Confirm-Step "não apareceu o telefone verde na barra (ele é só da chamada privada)"
Write-Host "   Saia da voz."

Write-Host ""
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
