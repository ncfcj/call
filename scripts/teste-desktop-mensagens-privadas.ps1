# Teste das conversas privadas no app desktop (conversas 02, ADR 0001): abrir a conversa com um
# amigo, mandar e receber, o "digitando", a ordem pela última mensagem, as não lidas (o contador,
# o ponto em Amigos e no ícone da barra de tarefas, nao-lidas 03), o histórico depois de reabrir o
# app e a caixa desligada depois de desfeita a amizade.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-mensagens-privadas.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-mensagens-privadas.ps1 -Api http://127.0.0.1:3001
#
# Você (no app) e dois robôs, a lu e o téo, que te pedem amizade e conversam com você.
# Em cada passo, o script confere a API e pergunta o que você viu.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

# Token do robô `$Nome`, guardado por 10 minutos: o access token dura 15, e o login tem limite de
# 10 por IP (depois, um a cada 6 s), que um login por chamada estoura no meio do teste.
$script:tokens = @{}
function Get-Token([string]$Nome) {
    $guardado = $script:tokens[$Nome]
    if ($guardado -and $guardado.Ate -gt (Get-Date)) { return $guardado.Token }
    $r = Invoke-Api POST "/auth/login" @{ login = (Get-LoginName $Nome); password = "senha-forte-1" }
    if ($r.Status -ne 200) { throw "login do $Nome falhou (status $($r.Status))" }
    $script:tokens[$Nome] = @{ Token = $r.Body.access_token; Ate = (Get-Date).AddMinutes(10) }
    $r.Body.access_token
}

# A conversa do robô `$Nome` com você (abre se preciso).
function Open-Dm([string]$Nome, [string]$Eu) {
    (Invoke-Api POST "/dms" @{ user_id = $Eu } (Get-Token $Nome)).Body
}

function Send-Dm([string]$Nome, [string]$Eu, [string]$Texto) {
    $dm = Open-Dm $Nome $Eu
    Invoke-Api POST "/channels/$($dm.channel_id)/messages" @{ content = $Texto } (Get-Token $Nome)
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
# O exe direto, noutra janela: um Ctrl+C no script não fecha o app junto.
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

$sufixo = Get-Random -Maximum 99999
$lu = "lu$sufixo"
$teo = "teo$sufixo"
foreach ($nome in $lu, $teo) { New-User $nome | Out-Null }

Write-Host "1. No app, entre com a sua conta e abra Amigos (o primeiro ícone da barra da esquerda)." -ForegroundColor Cyan
$eu = (Read-Host "Qual é o seu nome de usuário (o do login)").Trim().ToLower()
foreach ($nome in $lu, $teo) {
    $r = Invoke-Api POST "/friends/requests" @{ username = $eu } (Get-Token $nome)
    Test-Step "$nome pede amizade (201)" ($r.Status -eq 201) "(status $($r.Status): $($r.Body.message))"
}
Confirm-Step "o ícone de Amigos (o primeiro da barra da esquerda) mostra 2, um por pedido"
Write-Host "   Aceite os pedidos da $lu e do $teo."
Read-Host "Enter quando tiver aceitado os dois" | Out-Null
$amigos = @((Invoke-Api GET "/friends" $null (Get-Token $lu)).Body | Where-Object { $_.relation -eq "friend" })
Test-Step "para a lu, vocês são amigos" ($amigos.Count -eq 1)
$euId = $amigos[0].user.id

Write-Host ""
Write-Host "2. Clique na $lu, em 'Mensagens diretas'." -ForegroundColor Cyan
Confirm-Step "abriu a conversa com a $lu, vazia, com a caixa 'Mensagem (Enter envia)' embaixo"
$ws = Connect-Ws (Get-Token $lu)
$dm = Open-Dm $lu $euId
Send-Ws $ws @{ t = "TYPING_START"; d = @{ channel_id = $dm.channel_id } }
# O robô não manda heartbeat: fecha logo, antes de o servidor derrubar a conexão.
Close-Ws $ws
Confirm-Step "apareceu '$lu está digitando' embaixo da conversa (some em uns 8 s)"
$r = Send-Dm $lu $euId "oi! tudo bem?"
Test-Step "a lu manda uma mensagem (201)" ($r.Status -eq 201) "(status $($r.Status))"
Confirm-Step "a mensagem 'oi! tudo bem?' da $lu apareceu na hora, e o 'digitando' sumiu"
Write-Host "   Responda 'tudo ótimo' e aperte Enter no app."
Read-Host "Enter aqui quando tiver mandado" | Out-Null
$historico = @((Invoke-Api GET "/channels/$($dm.channel_id)/messages" $null (Get-Token $lu)).Body)
$ultima = $historico[-1]
Test-Step "a lu vê a sua resposta na conversa" ($ultima.author.id -eq $euId -and $ultima.content -eq "tudo ótimo") "(última: $($ultima.content))"

Write-Host ""
Write-Host "3. A ordem da lista segue a última mensagem." -ForegroundColor Cyan
Confirm-Step "em 'Mensagens diretas', a $lu está acima do $teo (vocês acabaram de conversar)"
$r = Send-Dm $teo $euId "e aí, sumido"
Test-Step "o teo manda uma mensagem (201)" ($r.Status -eq 201) "(status $($r.Status))"
Confirm-Step "o $teo mandou uma mensagem e subiu para cima da $lu, com um 1 vermelho ao lado do nome"
Write-Host "   Volte para a conversa com a $lu e mande qualquer mensagem."
Read-Host "Enter quando tiver mandado" | Out-Null
Confirm-Step "a $lu voltou para o topo, e o $teo continua com o 1"

Write-Host ""
Write-Host "4. Minimize o app (o _ da janela), sem fechar." -ForegroundColor Cyan
Read-Host "Enter quando tiver minimizado" | Out-Null
$r = Send-Dm $teo $euId "tá aí?"
Test-Step "o teo manda outra mensagem (201)" ($r.Status -eq 201) "(status $($r.Status))"
Confirm-Step "o ícone do Call na barra de tarefas mostra um círculo vermelho redondo com o número 2"
Write-Host "   Volte para o app, sem clicar no $teo."
Confirm-Step "o $teo mostra 2, e o ícone de Amigos (o primeiro da barra da esquerda) também mostra 2"

Write-Host ""
Write-Host "5. Feche o app (o X da janela). O script abre de novo." -ForegroundColor Cyan
Read-Host "Enter quando tiver fechado" | Out-Null
Start-Process $exe | Out-Null
Write-Host "   Entre de novo e abra Amigos, sem clicar em ninguém."
Confirm-Step "o $teo continua com 2 não lidas, e o 2 na barra de tarefas voltou"
Write-Host "   Clique no $teo."
Confirm-Step "o 2 do $teo, o de Amigos e o da barra de tarefas sumiram"
Write-Host "   Clique na ${lu}: a conversa aberta, com a janela em foco, conta como lida."
Confirm-Step "o histórico da conversa com a $lu continua lá, e a ordem da lista também"
Write-Host "   Abra as Configurações (a engrenagem), aba Notificações, desmarque as três opções e feche."
Read-Host "Enter quando tiver desmarcado e fechado, com a conversa da $lu na tela" | Out-Null
$r = Send-Dm $teo $euId "e agora?"
Test-Step "o teo manda mais uma (201)" ($r.Status -eq 201) "(status $($r.Status))"
Confirm-Step "o $teo mostra 1 na lista, mas o botão de Amigos e a barra de tarefas ficaram sem número"
Write-Host "   Marque as três opções de novo."
Confirm-Step "o 1 voltou no botão de Amigos e na barra de tarefas"
Write-Host "   Clique no $teo e depois volte para a $lu (o passo 6 começa com a conversa dela aberta)."
Read-Host "Enter quando estiver na conversa da $lu" | Out-Null

Write-Host ""
Write-Host "6. A $lu vai desfazer a amizade, com a conversa dela aberta no app." -ForegroundColor Cyan
Invoke-Api DELETE "/friends/$euId" $null (Get-Token $lu) | Out-Null
Confirm-Step "a $lu sumiu da lista, mas a conversa continua na tela, com a caixa desligada dizendo 'Vocês não são mais amigos'"
$r = Invoke-Api POST "/channels/$($dm.channel_id)/messages" @{ content = "ainda dá?" } (Get-Token $lu)
Test-Step "a lu também não manda mais (403)" ($r.Status -eq 403) "(status $($r.Status))"
Write-Host "   Clique em 'Amigos', no alto da coluna."
Confirm-Step "a conversa fechou e abriu a tela 'Pedidos de amizade'"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nConversas privadas e não lidas no app desktop (conversas 02, nao-lidas 03) OK." -ForegroundColor Green
