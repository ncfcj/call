# Teste das amizades no app desktop (amizades 01, ADR 0001): a tela de Amigos, os pedidos pelo
# nome e pelo menu de um membro, aceitar, recusar, cancelar, desfazer e a presença dos amigos.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-amigos.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-amigos.ps1 -Api http://127.0.0.1:3001
#
# Você (no app) e quatro robôs: o caio te pede amizade, a lia recusa o seu pedido, a bia está num
# servidor da dona em que você entra.
# Em cada passo, o script confere a API e pergunta o que você viu.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

# Token novo do robô `$Nome`: o access token dura 15 minutos, menos que este teste.
function Get-Token([string]$Nome) {
    (Invoke-Api POST "/auth/login" @{ username = $Nome; password = "senha-forte-1" }).Body.access_token
}

# A relação do robô `$Nome` com `$Com` (nome de usuário), ou "none".
function Get-Relation([string]$Nome, [string]$Com) {
    $lista = @((Invoke-Api GET "/friends" $null (Get-Token $Nome)).Body)
    $achou = @($lista | Where-Object { $_.user.username -eq $Com })
    if ($achou.Count -eq 0) { return "none" }
    return $achou[0].relation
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
foreach ($nome in "caio", "lia", "bia", "dona") { New-User "$nome$sufixo" | Out-Null }

Write-Host "1. No app, entre com a sua conta e clique no primeiro ícone da barra da esquerda (Amigos)." -ForegroundColor Cyan
Confirm-Step "abriu a tela de Amigos, com a caixa de nome de usuário e as seções ONLINE e OFFLINE"
$eu = (Read-Host "Qual é o seu nome de usuário (o do login)").Trim().ToLower()

Write-Host ""
Write-Host "2. O caio vai te pedir amizade." -ForegroundColor Cyan
$r = Invoke-Api POST "/friends/requests" @{ username = $eu } (Get-Token "caio$sufixo")
Test-Step "o caio pede amizade (201)" ($r.Status -eq 201) "(status $($r.Status): $($r.Body.message))"
Confirm-Step "na hora, o ícone de Amigos ganhou um ponto vermelho e o caio$sufixo apareceu em 'PEDIDOS RECEBIDOS'"
Write-Host "   Clique em 'Aceitar'."
Read-Host "Enter quando tiver aceitado" | Out-Null
Test-Step "para o caio, vocês são amigos" ((Get-Relation "caio$sufixo" $eu) -eq "friend")
Confirm-Step "o ponto vermelho sumiu, e o caio está em OFFLINE, apagado"

Write-Host ""
Write-Host "3. O caio vai abrir o app (um WebSocket) e depois fechar." -ForegroundColor Cyan
$ws = Connect-Ws (Get-Token "caio$sufixo")
Confirm-Step "o caio passou para ONLINE, com o círculo verde e o nome em negrito"
Close-Ws $ws
Confirm-Step "fechando, o caio voltou para OFFLINE"

Write-Host ""
Write-Host "4. Na caixa, digite lia$sufixo e clique em 'Enviar pedido'." -ForegroundColor Cyan
Read-Host "Enter quando tiver enviado" | Out-Null
Test-Step "a lia recebeu o pedido" ((Get-Relation "lia$sufixo" $eu) -eq "incoming")
Confirm-Step "apareceu o aviso verde 'Pedido de amizade enviado' e a lia está em 'PEDIDOS ENVIADOS'"
$r = Invoke-Api DELETE "/friends/requests/$((Invoke-Api GET "/friends" $null (Get-Token "lia$sufixo")).Body[0].user.id)" $null (Get-Token "lia$sufixo")
Test-Step "a lia recusa (204)" ($r.Status -eq 204) "(status $($r.Status))"
Confirm-Step "a lia sumiu de 'PEDIDOS ENVIADOS' sozinha"
Write-Host "   Agora digite ninguem$sufixo e envie."
Confirm-Step "apareceu o aviso 'Ninguém com esse nome de usuário.'"

Write-Host ""
Write-Host "5. Entre num servidor da dona, em que a bia também está." -ForegroundColor Cyan
$dona = Get-Token "dona$sufixo"
$servidor = (Invoke-Api POST "/guilds" @{ name = "Da dona $sufixo" } $dona).Body
Invoke-Api POST "/invites/$(New-Invite $servidor.id $dona)" $null (Get-Token "bia$sufixo") | Out-Null
Write-Host "   Entre pelo + com este convite:"
Write-Host "   $(New-Invite $servidor.id $dona)" -ForegroundColor Yellow
Write-Host "   Na lista de membros, clique com o botão direito na bia$sufixo e em 'Adicionar amigo'."
Read-Host "Enter quando tiver clicado" | Out-Null
Test-Step "a bia recebeu o pedido" ((Get-Relation "bia$sufixo" $eu) -eq "incoming")
Confirm-Step "com o botão direito de novo na bia, o menu não abre mais (já há pedido), e no seu próprio nome também não"
Write-Host "   Volte para Amigos e clique em 'Cancelar' no pedido da bia."
Read-Host "Enter quando tiver cancelado" | Out-Null
Test-Step "o pedido da bia foi cancelado" ((Get-Relation "bia$sufixo" $eu) -eq "none")

Write-Host ""
Write-Host "6. Clique em 'Desfazer' no caio e confirme." -ForegroundColor Cyan
Read-Host "Enter quando tiver desfeito" | Out-Null
Test-Step "para o caio, a amizade acabou" ((Get-Relation "caio$sufixo" $eu) -eq "none")
Confirm-Step "o diálogo perguntou 'Desfazer a amizade com caio$sufixo?' e o caio sumiu da lista"

Invoke-Api DELETE "/guilds/$($servidor.id)" $null (Get-Token "dona$sufixo") | Out-Null

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nAmizades no app desktop (amizades 01) OK." -ForegroundColor Green
