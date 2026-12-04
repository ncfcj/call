# Teste dos ajustes da chamada privada no app desktop, só com o que ainda não foi aprovado: a dica
# do telefone, os painéis da coluna, a aba Conta, o diálogo da chamada com ícones, a página da
# chamada em blocos, a chamada finalizada e a perdida na conversa, o cancelar, o toque em Opus (o
# .ogg do Discord) e o aviso de erro por cima das Configurações, o menu da dona do servidor e o
# texto branco nos botões. O teste completo da chamada é o scripts\teste-desktop-chamada-privada.ps1.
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
Write-Host "   Passe o mouse no telefone verde do cabeçalho."
Confirm-Step "a dica 'Ligar' aparece embaixo do botão, pequena e sem cobri-lo"
Confirm-Step "a dica tem um fundo mais escuro que a página, com uma borda fina, e se destaca do fundo"

Write-Host ""
Write-Host "2. A coluna e a aba Conta." -ForegroundColor Cyan
Confirm-Step "uma linha fina separa a barra de servidores da coluna, e o seu painel (nome, microfone e headset) tem um tom próprio, diferente da barra de servidores"
Confirm-Step "o seu painel não tem mais o botão da porta (sair da conta)"
Write-Host "   Abra as Configurações (a engrenagem)."
Confirm-Step "as abas são Conta, Áudio, Notificações e Sobre, com o texto branco nas que não estão abertas"
Write-Host "   Abra a aba Conta."
Confirm-Step "a aba mostra o seu nome, o seu @ e o botão vermelho 'Sair da conta' com a porta, em texto branco (não clique)"
Write-Host "   Feche as Configurações."

Write-Host ""
Write-Host "3. O diálogo da chamada. A $lu liga; atenda." -ForegroundColor Cyan
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Confirm-Step "o diálogo tem 'Atender' (verde, com o telefone) e 'Recusar' (vermelho, com o telefone deitado), os dois em texto branco"
Write-Host "   Clique em Atender."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe CALL_ACCEPTED" ($ev.t -eq "CALL_ACCEPTED") "($($ev | ConvertTo-Json -Compress -Depth 4))"

Write-Host ""
Write-Host "4. A página da chamada." -ForegroundColor Cyan
Confirm-Step "no alto da faixa escura, à esquerda, o avatar pequeno e o nome '$lu' como título, e a área da chamada um pouco abaixo"
Confirm-Step "vocês dois aparecem em blocos retangulares, lado a lado, com um contorno quase invisível"
Write-Host "   Fale alguma coisa."
Confirm-Step "o contorno do seu bloco acende em verde enquanto você fala"
Confirm-Step "depois de conectar, não aparece mais 'Voz conectada' na faixa (só os blocos e os três botões)"
Confirm-Step "embaixo da coluna, o painel 'Voz conectada / Em chamada com $lu' tem um fundo esverdeado, separado do seu painel por uma linha"
Write-Host "   Passe o mouse no telefone deitado vermelho da faixa."
Confirm-Step "a dica 'Desligar' tem o fundo mais escuro e a borda, e se destaca da faixa"
Test-Step "a lu desliga (204)" ((Call-Api "/end") -eq 204)
Close-Ws $ws
Confirm-Step "nenhum aviso no alto; a conversa ganhou a linha 'Chamada finalizada com $lu', com o telefone deitado verde e a hora"
Confirm-Step "o botão de Amigos não ganhou número de não lida por causa da chamada finalizada"

Write-Host ""
Write-Host "5. Você liga e desliga antes de ela atender." -ForegroundColor Cyan
$ws = Connect-Robo
Write-Host "   Clique no telefone do cabeçalho."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe o CALL_RING de você" ($ev.t -eq "CALL_RING" -and $ev.d.caller.id -eq $euId) "($($ev | ConvertTo-Json -Compress -Depth 4))"
Confirm-Step "a faixa mostra 'Chamando $lu...' e o botão vermelho 'Desligar', com o telefone deitado e o texto branco"
Write-Host "   Clique em Desligar."
$ev = Receive-Call $ws 50000
Test-Step "a lu recebe CALL_ENDED cancelled" ($ev.t -eq "CALL_ENDED" -and $ev.d.reason -eq "cancelled") "($($ev | ConvertTo-Json -Compress -Depth 4))"
Close-Ws $ws
Confirm-Step "a faixa sumiu, o cabeçalho com o nome e o telefone voltou, e a conversa ganhou a linha 'Chamada perdida de' com o seu nome"

Write-Host ""
Write-Host "6. O toque em Opus (o .ogg do Discord) e o erro por cima das Configurações." -ForegroundColor Cyan
Write-Host "   Abra Configurações > Notificações."
Confirm-Step "a seção 'Toque da chamada' diz só 'Atual: Padrão', sem o 'Toca em loop...', e o 'Ouvir' tem texto branco"
Write-Host "   Clique em 'Escolher arquivo' e escolha o .ogg que você baixou do Discord."
Confirm-Step "apareceu o aviso verde 'Toque da chamada trocado', e 'Atual:' mostra o nome do arquivo"
Write-Host "   Clique em 'Ouvir' e depois em 'Parar'."
Confirm-Step "o áudio do Discord tocou e parou"
$falso = Join-Path $env:TEMP "nao-e-audio.mp3"
Set-Content -Path $falso -Value "isto nao e audio"
Write-Host "   Clique em 'Escolher arquivo' e escolha $falso (um texto com nome de mp3)."
Confirm-Step "um aviso vermelho apareceu por cima das Configurações, dizendo que o arquivo não serve, e o toque anterior continua"
Write-Host "   Espere uns 6 s sem mexer."
Confirm-Step "o aviso vermelho sumiu sozinho"
Remove-Item $falso -ErrorAction SilentlyContinue
Write-Host "   Feche as Configurações. A $lu liga."
$ws = Connect-Robo
Test-Step "a lu liga (204)" ((Call-Api "") -eq 204)
[void](Receive-Call $ws)
Confirm-Step "o áudio do Discord toca em loop no lugar do toque padrão"
Write-Host "   Recuse."
[void](Receive-Call $ws 50000)
Close-Ws $ws
Write-Host "   Em Configurações > Notificações, clique em 'Usar o padrão' e feche."
Read-Host "Enter quando tiver voltado ao padrão" | Out-Null

Write-Host ""
Write-Host "7. O menu da dona do servidor e os botões dos diálogos." -ForegroundColor Cyan
$guild = (Invoke-Api POST "/guilds" @{ name = "Voz da $lu" } (Get-Token $lu)).Body
$codigo = New-Invite $guild.id (Get-Token $lu)
Write-Host "   Entre no servidor com o convite $codigo (o + da barra da esquerda)."
Read-Host "Enter quando tiver entrado" | Out-Null
Write-Host "   Clique com o botão direito na $lu (a dona) na lista de membros."
Confirm-Step "o menu abriu, com 'Ligar' e 'Enviar mensagem'"
Write-Host "   Feche o menu."
$r = Invoke-Api PUT "/guilds/$($guild.id)/owner" @{ user_id = $euId } (Get-Token $lu)
Test-Step "a lu passa o servidor para você (200)" ($r.Status -eq 200) "(status $($r.Status): $($r.Body.message))"
Write-Host "   Clique com o botão direito no ícone do servidor e em 'Sair do servidor'."
Confirm-Step "no diálogo 'Sair do servidor', os botões 'Cancelar' e 'Transferir e sair' têm o texto branco"
Write-Host "   Escolha a $lu e clique em 'Transferir e sair'."
Confirm-Step "na confirmação, os botões também têm o texto branco"
Write-Host "   Confirme."
Read-Host "Enter quando tiver confirmado" | Out-Null
$membros = @((Invoke-Api GET "/guilds/$($guild.id)/members" $null (Get-Token $lu)).Body)
Test-Step "você saiu do servidor" (-not ($membros | Where-Object { $_.user.id -eq $euId }))

Write-Host ""
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
