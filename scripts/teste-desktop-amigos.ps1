# Teste das amizades no app desktop (amizades 01, ADR 0001): a tela de Amigos, os pedidos pelo
# "+" e pelo menu de um membro, aceitar, recusar, cancelar e desfazer pelo botão direito, e a
# presença dos amigos.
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
    (Invoke-Api POST "/auth/login" @{ login = (Get-LoginName $Nome); password = "senha-forte-1" }).Body.access_token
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
Confirm-Step "na coluna dos canais apareceram o título 'Amigos' em negrito, sem contorno, um '+' azul e centralizado ao lado e 'MENSAGENS DIRETAS'; no meio, 'Pedidos de amizade'"
$eu = (Read-Host "Qual é o seu nome de usuário (o do login)").Trim().ToLower()

Write-Host ""
Write-Host "2. O caio vai te pedir amizade." -ForegroundColor Cyan
$r = Invoke-Api POST "/friends/requests" @{ username = $eu } (Get-Token "caio$sufixo")
Test-Step "o caio pede amizade (201)" ($r.Status -eq 201) "(status $($r.Status): $($r.Body.message))"
Confirm-Step "na hora, o ícone de Amigos ganhou um ponto vermelho, o título Amigos um 1 vermelho, e o caio$sufixo apareceu em 'RECEBIDOS', com os botões Aceitar e Recusar"
Write-Host "   Clique em 'Aceitar'."
Read-Host "Enter quando tiver aceitado" | Out-Null
Test-Step "para o caio, vocês são amigos" ((Get-Relation "caio$sufixo" $eu) -eq "friend")
Confirm-Step "o ponto vermelho sumiu, e o caio está em 'MENSAGENS DIRETAS', com o nome apagado"
Write-Host "   Clique com o botão esquerdo no caio, em 'MENSAGENS DIRETAS'."
Confirm-Step "nenhum menu abriu: o caio ficou selecionado e o meio mostrou o começo da conversa com ele"
Write-Host "   Clique no ícone de Amigos, na barra da esquerda, para voltar aos pedidos."

Write-Host ""
Write-Host "3. O caio vai abrir o app (um WebSocket) e depois fechar." -ForegroundColor Cyan
$ws = Connect-Ws (Get-Token "caio$sufixo")
Confirm-Step "o caio ganhou o círculo verde no avatar, e o nome dele acendeu"
Close-Ws $ws
Confirm-Step "fechando, o círculo verde sumiu, e o nome voltou a ficar apagado"

Write-Host ""
Write-Host "4. Clique no '+' ao lado de Amigos, digite lia$sufixo e clique em 'Enviar pedido'." -ForegroundColor Cyan
Read-Host "Enter quando tiver enviado" | Out-Null
Test-Step "a lia recebeu o pedido" ((Get-Relation "lia$sufixo" $eu) -eq "incoming")
Confirm-Step "o diálogo fechou, apareceu o aviso verde 'Pedido de amizade enviado', e a lia está em 'ENVIADOS', com 'Aguardando resposta'"
$r = Invoke-Api DELETE "/friends/requests/$((Invoke-Api GET "/friends" $null (Get-Token "lia$sufixo")).Body[0].user.id)" $null (Get-Token "lia$sufixo")
Test-Step "a lia recusa (204)" ($r.Status -eq 204) "(status $($r.Status))"
Confirm-Step "a lia sumiu de 'ENVIADOS' sozinha"
Write-Host "   Agora, pelo '+', digite ninguem$sufixo e envie."
Confirm-Step "o diálogo continuou aberto, com 'Ninguém com esse nome de usuário.' em vermelho; feche-o em Cancelar"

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
Write-Host "   Clique com o botão direito na bia de novo."
Confirm-Step "o menu agora mostra 'Cancelar pedido' no lugar de 'Adicionar amigo', e no seu próprio nome o menu não abre"
Write-Host "   Clique em 'Cancelar pedido'."
Read-Host "Enter quando tiver cancelado" | Out-Null
Test-Step "o pedido pelo menu do membro foi cancelado" ((Get-Relation "bia$sufixo" $eu) -eq "none")
Write-Host "   Peça amizade à bia de novo pelo botão direito, volte para Amigos e clique em 'Remover', ao lado de 'Aguardando resposta'."
Read-Host "Enter quando tiver removido" | Out-Null
Test-Step "o pedido da bia foi cancelado" ((Get-Relation "bia$sufixo" $eu) -eq "none")

Write-Host ""
Write-Host "6. Clique com o botão direito no caio, em 'MENSAGENS DIRETAS', depois em 'Desfazer amizade', e confirme." -ForegroundColor Cyan
Read-Host "Enter quando tiver desfeito" | Out-Null
Test-Step "para o caio, a amizade acabou" ((Get-Relation "caio$sufixo" $eu) -eq "none")
Confirm-Step "o diálogo perguntou 'Desfazer a amizade com caio$sufixo?' e o caio sumiu da lista"

Invoke-Api DELETE "/guilds/$($servidor.id)" $null (Get-Token "dona$sufixo") | Out-Null

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nAmizades no app desktop (amizades 01) OK." -ForegroundColor Green
