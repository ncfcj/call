# Teste da chamada privada no app desktop (chamada-privada 02): receber com o diálogo e o toque,
# recusar, deixar desistir, atender e desligar, a página da chamada, ligar e cancelar, uma voz por
# vez, ligar para quem está offline, Ligar e Enviar mensagem no menu de uma pessoa, o toque
# personalizado e sair do servidor só pelo menu (o dono passa o servidor antes).
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-chamada-privada.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-chamada-privada.ps1 -Api http://127.0.0.1:3001
#
# Você (no app) e a robô lu, que liga, atende e desliga pela API. O áudio da lu não existe: a
# fala de verdade (ouvir e ser ouvido, mudo e Push-to-Talk) precisa de duas pessoas. Para isso,
# abra o app em outra máquina (ou numa segunda conta do Windows) com outra conta, faça amizade e
# liguem um para o outro.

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
$lu = "lu$sufixo"
New-User $lu | Out-Null

Write-Host "1. No app, entre com a sua conta e abra Amigos (o primeiro ícone da barra da esquerda)." -ForegroundColor Cyan
$eu = (Read-Host "Qual é o seu nome de usuário (o do login)").Trim().ToLower()
$r = Invoke-Api POST "/friends/requests" @{ username = $eu } (Get-Token $lu)
Test-Step "a $lu pede amizade (201)" ($r.Status -eq 201) "(status $($r.Status): $($r.Body.message))"
Write-Host "   Aceite o pedido da $lu e clique nela, em 'MENSAGENS DIRETAS'."
Read-Host "Enter quando a conversa com a $lu estiver aberta" | Out-Null
$amigos = @((Invoke-Api GET "/friends" $null (Get-Token $lu)).Body | Where-Object { $_.relation -eq "friend" })
Test-Step "para a lu, vocês são amigos" ($amigos.Count -eq 1)
$euId = $amigos[0].user.id
$dm = (Invoke-Api POST "/dms" @{ user_id = $euId } (Get-Token $lu)).Body.channel_id
Confirm-Step "o cabeçalho da conversa tem, à direita, um botão verde com o ícone de telefone (passe o mouse: 'Ligar')"

Write-Host ""
Write-Host "2. A $lu liga. Recuse." -ForegroundColor Cyan
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Confirm-Step "apareceu, no meio da tela e com tudo centralizado nele, o diálogo '$lu está ligando' com Atender e Recusar, e um toque soa em loop"
Write-Host "   Clique em Recusar."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe CALL_ENDED declined" ($ev.t -eq "CALL_ENDED" -and $ev.d.reason -eq "declined") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Close-Ws $ws
Confirm-Step "o diálogo fechou e o toque parou"
Confirm-Step "a conversa ganhou, centralizada, a linha 'Chamada perdida de $lu' com um telefone vermelho e a hora"

Write-Host ""
Write-Host "3. Sem trazer a janela para cima: minimize o app, a $lu liga e você não atende." -ForegroundColor Cyan
Write-Host "   Abra Configurações > Notificações."
Confirm-Step "a seção 'Chamadas' tem 'Mostrar a chamada recebida por cima dos outros apps' marcado, e 'Atender: sem atalho' e 'Recusar: sem atalho', cada um com 'Escolher tecla'"
Write-Host "   Desmarque 'Mostrar a chamada recebida por cima dos outros apps', feche as Configurações e minimize o app (o _ da janela)."
Read-Host "Enter quando tiver minimizado" | Out-Null
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Confirm-Step "o app continua minimizado, o botão do Call na barra de tarefas pisca, e o toque soa"
Write-Host "   Não atenda: a chamada desiste em 30 s."
$ev = Receive-Call $ws 40000
Test-Step "a lu recebe CALL_ENDED missed" ($ev.t -eq "CALL_ENDED" -and $ev.d.reason -eq "missed") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Close-Ws $ws
Write-Host "   Volte para o app."
Confirm-Step "o toque parou, a barra parou de piscar, não há aviso no alto, e a conversa tem a segunda linha 'Chamada perdida de $lu'"

Write-Host ""
Write-Host "3b. Com a janela por cima: a $lu liga com outro app na frente do Call." -ForegroundColor Cyan
Write-Host "   Marque de volta a opção em Configurações > Notificações, feche as Configurações e minimize o app."
Read-Host "Enter quando tiver minimizado" | Out-Null
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Confirm-Step "o Call voltou sozinho para a frente, por cima dos outros apps, com o diálogo '$lu está ligando'"
Write-Host "   Clique em Recusar e depois clique em outro app (o Call não fica mais por cima)."
[void](Receive-Call $ws 50000)
Close-Ws $ws
Confirm-Step "depois de recusar, o outro app passa para a frente do Call normalmente"

Write-Host ""
Write-Host "4. A $lu liga. Atenda, e ela desliga." -ForegroundColor Cyan
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Write-Host "   Clique em Atender."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe CALL_ACCEPTED" ($ev.t -eq "CALL_ACCEPTED") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Confirm-Step "o diálogo fechou e a conversa virou a página da chamada: sem o cabeçalho com o nome e o telefone, a faixa escura de ponta a ponta com os avatares grandes de vocês dois e 'Voz conectada', e as mensagens embaixo"
Confirm-Step "a faixa tem três botões de ícone: um microfone e um headset no cinza, e um telefone deitado no vermelho"
Write-Host "   Clique no microfone da faixa."
Confirm-Step "o botão do microfone ficou vermelho com o microfone cortado (o de baixo, na coluna, também)"
Write-Host "   Clique no headset da faixa."
Confirm-Step "o headset ficou vermelho e cortado, e o microfone continua vermelho e cortado"
Write-Host "   Clique no headset e, se o microfone continuar cortado, nele também."
Confirm-Step "os dois voltaram ao cinza, sem o corte"
Confirm-Step "o painel embaixo da coluna mostra 'Voz conectada', 'Em chamada com $lu' e o telefone deitado vermelho; o 'Sair' da conta virou uma porta entreaberta"
Write-Host "   Clique com o botão direito na $lu, em 'MENSAGENS DIRETAS'."
Confirm-Step "o menu não tem 'Ligar' (vocês já estão em chamada), só 'Enviar mensagem' e 'Desfazer amizade'"
Write-Host "   Feche o menu (Esc ou clique fora)."
Write-Host "   Fale alguma coisa: o seu avatar grande ganha um anel verde enquanto você fala."
Confirm-Step "o anel verde aparece no seu avatar quando você fala"
Test-Step "a lu desliga (204)" ((Call-Api "/end") -eq 204)
Close-Ws $ws
Confirm-Step "a página da chamada e o painel de voz sumiram, o aviso diz 'A chamada com $lu terminou.' e o telefone voltou ao cabeçalho"

Write-Host ""
Write-Host "5. Você liga e cancela." -ForegroundColor Cyan
$ws = Connect-Robo
Write-Host "   Clique no telefone do cabeçalho."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe o CALL_RING de você" ($ev.t -eq "CALL_RING" -and $ev.d.caller.id -eq $euId) "($($ev | ConvertTo-Json -Compress -Depth 4))"
Confirm-Step "a página da chamada mostra os dois avatares (o da $lu apagado), 'Chamando $lu...' e o botão Cancelar"
Write-Host "   Clique em Cancelar."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe CALL_ENDED cancelled" ($ev.t -eq "CALL_ENDED" -and $ev.d.reason -eq "cancelled") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Close-Ws $ws
Confirm-Step "a página da chamada sumiu e o telefone voltou ao cabeçalho"

Write-Host ""
Write-Host "6. Uma voz por vez. A $lu cria um servidor para você entrar no canal de voz." -ForegroundColor Cyan
$guild = (Invoke-Api POST "/guilds" @{ name = "Voz da $lu" } (Get-Token $lu)).Body
$codigo = New-Invite $guild.id (Get-Token $lu)
Write-Host "   No app, entre no servidor com o convite $codigo (o + da barra da esquerda) e volte para a conversa com a $lu."
Read-Host "Enter quando tiver entrado e voltado para a conversa" | Out-Null
$ws = Connect-Robo
Write-Host "   Clique no telefone do cabeçalho."
[void](Receive-Call $ws 50000)
Test-Step "a lu atende (204)" ((Call-Api "/accept") -eq 204)
# O CALL_ACCEPTED do próprio atendimento chega à lu também.
[void](Receive-Call $ws)
Confirm-Step "você está em chamada com a $lu (o painel mostra 'Em chamada com $lu')"
Write-Host "   Entre no canal de voz 'Geral' do servidor 'Voz da $lu'."
$ev = Receive-Call $ws 50000
Test-Step "a chamada privada acabou: a lu recebe CALL_ENDED hung_up" ($ev.t -eq "CALL_ENDED" -and $ev.d.reason -eq "hung_up") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Close-Ws $ws
Confirm-Step "o painel mostra 'Voz conectada' e o nome do canal 'Geral', com o telefone deitado vermelho (passe o mouse: 'Sair da voz')"
Write-Host "   Ainda no canal de voz, a $lu liga."
Write-Host "   Volte para Amigos e a conversa com a $lu (o diálogo aparece em qualquer tela)."
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Write-Host "   Clique em Atender."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe CALL_ACCEPTED" ($ev.t -eq "CALL_ACCEPTED")
Confirm-Step "você saiu do canal 'Geral', e o painel mostra 'Em chamada com $lu'"
Write-Host "   Clique no telefone deitado vermelho, no painel."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe CALL_ENDED hung_up" ($ev.t -eq "CALL_ENDED" -and $ev.d.reason -eq "hung_up") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Close-Ws $ws

Write-Host ""
Write-Host "7. Ligar para a $lu offline, e ela conectar enquanto toca." -ForegroundColor Cyan
Write-Host "   Clique no telefone e, em seguida, Enter aqui (dentro de 30 s)."
Read-Host "Enter logo depois de clicar no telefone" | Out-Null
$ws = Connect-Robo
$ev = Receive-Call $ws
Test-Step "a lu conecta e recebe o CALL_RING que ainda toca" ($ev.t -eq "CALL_RING" -and $ev.d.caller.id -eq $euId) "($($ev | ConvertTo-Json -Compress -Depth 4))"
Test-Step "a lu atende (204)" ((Call-Api "/accept") -eq 204)
Confirm-Step "o painel mostra 'Em chamada com $lu'"
Test-Step "a lu desliga (204)" ((Call-Api "/end") -eq 204)
Close-Ws $ws

Write-Host ""
Write-Host "8. Ligar e Enviar mensagem no menu do botão direito." -ForegroundColor Cyan
Write-Host "   Abra o servidor 'Voz da $lu' e clique com o botão direito na $lu, na lista de membros."
Confirm-Step "o menu tem 'Ligar' em verde claro com um telefone branco num quadrado verde, e 'Enviar mensagem' com uma carta branca"
Write-Host "   Clique em 'Enviar mensagem'."
Confirm-Step "abriu a tela de Amigos com a conversa da $lu"
$ws = Connect-Robo
Write-Host "   Clique com o botão direito na $lu, em 'MENSAGENS DIRETAS', e depois em 'Ligar'."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe o CALL_RING de você" ($ev.t -eq "CALL_RING" -and $ev.d.caller.id -eq $euId) "($($ev | ConvertTo-Json -Compress -Depth 4))"
Test-Step "a lu recusa (204)" ((Call-Api "/decline") -eq 204)
Close-Ws $ws
Confirm-Step "o aviso diz '$lu recusou a chamada.', e a conversa ganhou a linha 'Chamada perdida de' com o seu nome"

Write-Host ""
Write-Host "9. O toque personalizado." -ForegroundColor Cyan
Write-Host "   Abra as Configurações (a engrenagem), aba Notificações."
Confirm-Step "a seção 'Toque da chamada' diz 'Atual: Padrão', com os botões 'Escolher arquivo' e 'Ouvir'"
Write-Host "   Clique em 'Ouvir' e depois em 'Parar'."
Confirm-Step "o toque padrão tocou e parou"
Write-Host "   Clique em 'Escolher arquivo' e escolha um áudio seu (mp3, wav, ogg ou flac) de até 60 s."
Confirm-Step "apareceu o aviso verde 'Toque da chamada trocado', e 'Atual:' mostra o nome do arquivo"
Write-Host "   Se tiver um áudio com mais de 60 s, escolha ele também (pule se não tiver)."
Confirm-Step "o áudio longo foi recusado com o aviso de que passa de 60 s, e o toque anterior continua (s se pulou)"
Write-Host "   Feche as Configurações. A $lu liga."
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Confirm-Step "o seu áudio toca em loop no lugar do toque padrão"
Write-Host "   Recuse."
[void](Receive-Call $ws 50000)
Close-Ws $ws
Write-Host "   Feche o app (o X) e o script abre de novo. Entre e abra Configurações > Notificações."
Read-Host "Enter quando tiver fechado o app" | Out-Null
Start-Process $exe | Out-Null
Read-Host "Enter quando estiver na aba Notificações" | Out-Null
Confirm-Step "o seu toque continua escolhido depois de reabrir o app"
Write-Host "   Clique em 'Usar o padrão'."
Confirm-Step "'Atual:' voltou para 'Padrão'"

Write-Host ""
Write-Host "10. Sair do servidor, só pelo menu do ícone e pelas Configurações." -ForegroundColor Cyan
Write-Host "   Feche as Configurações e abra o servidor 'Voz da $lu'."
Confirm-Step "a coluna de canais não tem mais o botão 'Sair do servidor'"
$r = Invoke-Api PUT "/guilds/$($guild.id)/owner" @{ user_id = $euId } (Get-Token $lu)
Test-Step "a lu passa o servidor para você (200)" ($r.Status -eq 200) "(status $($r.Status): $($r.Body.message))"
Write-Host "   Clique com o botão direito no ícone do servidor 'Voz da $lu'."
Confirm-Step "o menu tem uma engrenagem em 'Configurações do servidor', uma porta vermelha em 'Sair do servidor' e um X branco num quadrado vermelho em 'Excluir servidor'"
Write-Host "   Clique em 'Sair do servidor'."
Confirm-Step "abriu 'Sair do servidor', pedindo para escolher quem fica com ele antes de sair"
Write-Host "   Escolha a $lu, clique em 'Transferir e sair' e confirme."
Read-Host "Enter quando tiver confirmado" | Out-Null
$g = (Invoke-Api GET "/guilds/$($guild.id)" $null (Get-Token $lu)).Body
$luId = (Invoke-Api GET "/users/@me" $null (Get-Token $lu)).Body.id
Test-Step "a lu voltou a ser a dona" ($g.owner_id -eq $luId) "(dono: $($g.owner_id))"
$membros = @((Invoke-Api GET "/guilds/$($guild.id)/members" $null (Get-Token $lu)).Body)
Test-Step "você saiu do servidor" (-not ($membros | Where-Object { $_.user.id -eq $euId }))
Confirm-Step "o servidor 'Voz da $lu' sumiu da barra da esquerda"

Write-Host ""
Write-Host "11. Atalhos de atender e recusar, com o Call atrás de outro app." -ForegroundColor Cyan
Write-Host "   Abra Configurações > Notificações. Em 'Atender', clique em 'Escolher tecla' e aperte F9; em 'Recusar', F10."
Confirm-Step "a seção mostra 'Atender: F9' e 'Recusar: F10'"
Write-Host "   Desmarque 'Mostrar a chamada recebida por cima dos outros apps', feche as Configurações e clique em outro app (o Bloco de Notas, por exemplo)."
Read-Host "Enter com o outro app na frente" | Out-Null
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Write-Host "   Sem trocar de app, aperte F10."
$ev = Receive-Call $ws 50000
Test-Step "F10 recusou (CALL_ENDED declined)" ($ev.t -eq "CALL_ENDED" -and $ev.d.reason -eq "declined") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Test-Step "a lu liga de novo (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Write-Host "   Sem trocar de app, aperte F9."
$ev = Receive-Call $ws 50000
Test-Step "F9 atendeu (CALL_ACCEPTED)" ($ev.t -eq "CALL_ACCEPTED") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Test-Step "a lu desliga (204)" ((Call-Api "/end") -eq 204)
Close-Ws $ws
Write-Host "   Fora de chamada, aperte F9 no outro app."
Confirm-Step "o F9 chegou ao outro app normalmente (os atalhos só valem enquanto toca)"
Write-Host "   No Call, volte a marcar a opção de ficar por cima e, nos dois atalhos, clique em 'Escolher tecla' e aperte Esc."
Confirm-Step "os dois voltaram a 'sem atalho'"

Write-Host ""
Write-Host "Regressão: rode também scripts\teste-desktop-voz.ps1 e scripts\teste-desktop-ptt.ps1."
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nChamada privada no app desktop (chamada-privada 02) OK." -ForegroundColor Green
