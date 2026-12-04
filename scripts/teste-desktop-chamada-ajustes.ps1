# Teste dos ajustes da chamada privada no app desktop, só com o que ainda não foi aprovado: o aviso
# de erro no canto de cima, sem a faixa vermelha, sumindo sozinho, e os ícones do resto dos menus
# de uma pessoa. O teste completo da chamada é o scripts\teste-desktop-chamada-privada.ps1.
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

Write-Host ""
Write-Host "2. O aviso de erro com as Configurações abertas." -ForegroundColor Cyan
$falso = Join-Path $env:TEMP "nao-e-audio.mp3"
Set-Content -Path $falso -Value "isto nao e audio"
Write-Host "   Abra Configurações > Notificações, clique em 'Escolher arquivo' e escolha $falso."
Confirm-Step "o aviso vermelho apareceu no canto de cima, à direita, por cima das Configurações"
Write-Host "   Espere uns 6 s sem mexer."
Confirm-Step "o aviso sumiu sozinho"
Remove-Item $falso -ErrorAction SilentlyContinue
Write-Host "   Feche as Configurações."

Write-Host ""
Write-Host "3. O aviso sem diálogo aberto: você liga e a $lu recusa." -ForegroundColor Cyan
$ws = Connect-Robo
Write-Host "   Clique no telefone do cabeçalho."
[void](Receive-Call $ws 50000)
Test-Step "a lu recusa (204)" ((Call-Api "/decline") -eq 204)
Close-Ws $ws
Confirm-Step "'$lu recusou a chamada.' apareceu no canto de cima, à direita, e não há mais a faixa vermelha atravessando o alto da tela"
Write-Host "   Espere uns 6 s."
Confirm-Step "o aviso sumiu sozinho"

Write-Host ""
Write-Host "4. Os ícones do menu de uma pessoa no servidor." -ForegroundColor Cyan
$guild = (Invoke-Api POST "/guilds" @{ name = "Voz da $lu" } (Get-Token $lu)).Body
$codigo = New-Invite $guild.id (Get-Token $lu)
Write-Host "   Entre no servidor com o convite $codigo (o + da barra da esquerda)."
Read-Host "Enter quando tiver entrado" | Out-Null
$r = Invoke-Api PUT "/guilds/$($guild.id)/owner" @{ user_id = $euId } (Get-Token $lu)
Test-Step "a lu passa o servidor para você (200)" ($r.Status -eq 200) "(status $($r.Status): $($r.Body.message))"
Write-Host "   Clique com o botão direito na $lu, na lista de membros."
Confirm-Step "cada opção tem o seu ícone, alinhado com os outros: telefone verde em 'Ligar', carta em 'Enviar mensagem', relógio em 'Dar timeout', pessoa com coroa em 'Nomear moderador' e bota vermelha em 'Expulsar' (em vermelho)"
Write-Host "   Clique em 'Nomear moderador' e abra o menu dela de novo."
Confirm-Step "'Destituir moderador' tem a pessoa com coroa"
Write-Host "   Clique em 'Dar timeout' e escolha '5 minutos'; abra o menu dela de novo."
Confirm-Step "'Tirar timeout' tem o relógio"
Write-Host "   Feche o menu."

Write-Host ""
Write-Host "5. Os ícones do menu de um pedido de amizade." -ForegroundColor Cyan
$ana = "ana$sufixo"
New-User $ana | Out-Null
$r = Invoke-Api POST "/friends/requests" @{ username = $eu } (Get-Token $ana)
Test-Step "a $ana pede amizade (201)" ($r.Status -eq 201) "(status $($r.Status): $($r.Body.message))"
Write-Host "   Abra Amigos e clique com o botão direito no pedido da $ana."
Confirm-Step "'Aceitar pedido' tem a pessoa com o +, e 'Recusar pedido' o X branco no quadrado vermelho, em vermelho"
Write-Host "   Clique em 'Recusar pedido'."
Read-Host "Enter quando tiver recusado" | Out-Null

Write-Host ""
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
