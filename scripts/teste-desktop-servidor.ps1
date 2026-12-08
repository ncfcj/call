# Teste da issue 07 de governanca no app desktop: o menu do botão direito no ícone do servidor,
# a aba Servidor das Configurações, os diálogos de transferência e de moderação (com busca),
# sair, excluir e a lista de membros ao vivo.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-servidor.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-servidor.ps1 -Api http://127.0.0.1:3001
#
# Você (no app) e dois robôs, o rui e a dona.
# Parte 1: você cria um servidor, o rui entra, você liga um interruptor e passa o servidor para
# ele pelo diálogo de transferência; ele te nomeia moderador, e você sai pelo menu do ícone.
# Parte 2: o rui entra e sai de um servidor seu, você o exclui, e a dona exclui o dela com você
# dentro.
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

# Os ids dos servidores de `$Token`, sempre como lista.
function Get-Servidores($Token) {
    return , @(@((Invoke-Api GET "/users/@me/guilds" $null $Token).Body) | ForEach-Object { $_.id })
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
# Um servidor de antes deste branch não tem a rota de transferência nem os eventos novos.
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
New-User "rui$sufixo" | Out-Null
$rui = Get-Token "rui$sufixo"
$ruiId = (Invoke-Api GET "/users/@me" $null $rui).Body.id

Write-Host "Parte 1: você é o dono" -ForegroundColor Cyan
Write-Host "1. No app, entre com a sua conta e crie um servidor (o + na barra)."
Write-Host "   (Se já tiver outro servidor: abra o +, clique no ícone de outro servidor e veja o diálogo fechar.)"
Confirm-Step "o diálogo do + tem as seções 'Criar um servidor' e 'Entrar com um convite', um 'ou' entre elas e o botão 'Cancelar'"
Write-Host "   Depois, clique em 'Convite', escolha 'Com prazo' e 'Sem limite', gere e copie o código (o 'Copiar' do diálogo)."
Confirm-Step "apareceu 'Convite copiado' em verde claro no canto de cima à direita, e sumiu em uns 2 segundos"
Confirm-Step "a barra de canais tem um tom diferente do chat"
$codigo = Read-Host "Cole o código do convite"
$guild = (Invoke-Api POST "/invites/$($codigo.Trim())" $null $rui).Body
$g = $guild.id
Test-Step "o rui entrou em '$($guild.name)'" ((Get-Servidores $rui) -contains $g)
Confirm-Step "o rui$sufixo apareceu na lista de membros sem você clicar em nada"
Write-Host "   Botão direito no rui$sufixo, na lista de membros."
Confirm-Step "o menu mostra 'Dar timeout', 'Nomear moderador' e, por último, 'Expulsar'"
Write-Host "   Feche o menu clicando fora dele."
Write-Host "   Botão direito no ícone do servidor."
Confirm-Step "o menu tem um tom diferente do fundo e mostra só 'Configurações do servidor' e 'Excluir servidor'"

Write-Host ""
Write-Host "2. No menu, 'Configurações do servidor' (abre na aba Servidor)." -ForegroundColor Cyan
Confirm-Step "as Configurações estão maiores, por cima do app, com a lista de membros visível atrás"
Write-Host "   Olhe as abas Áudio e Sobre, e volte para a aba Servidor."
Confirm-Step "no Áudio, Microfone, Saída, Modo de entrada e Teste estão bem separados, e o Sobre não tem mais o texto 'Chat de texto e voz...'"
Confirm-Step "'Transferir titularidade' e 'Moderação' estão lado a lado, e 'Excluir servidor' fica logo abaixo deles"
Write-Host "   Clique em 'Moderação' e ligue 'Expulsar membros'."
Read-Host "Enter depois de ligar" | Out-Null
$rui = Get-Token "rui$sufixo"
Test-Step "o interruptor ligou na API" ((Invoke-Api GET "/guilds/$g" $null $rui).Body.moderation.kick -eq $true)
Write-Host "   Na busca do diálogo, digite parte do nome do rui; depois, 'zzz'."
Confirm-Step "a busca achou o rui, e com 'zzz' apareceu 'Ninguém com esse nome.'"
Write-Host "   Feche o diálogo de Moderação."

Write-Host ""
Write-Host "3. Clique em 'Transferir titularidade'. Busque o rui$sufixo, escolha e clique em 'Transferir'." -ForegroundColor Cyan
Write-Host "   No 'tem certeza?', primeiro 'Cancelar'; depois clique em 'Transferir' de novo e confirme."
Confirm-Step "o 'Transferir' só ligou depois de escolher alguém, e a linha escolhida ficou marcada"
Read-Host "Enter depois de transferir" | Out-Null
$rui = Get-Token "rui$sufixo"
Test-Step "o rui é o dono na API" ((Invoke-Api GET "/guilds/$g" $null $rui).Body.owner_id -eq $ruiId)
Confirm-Step "apareceu o aviso de que o rui$sufixo agora é o dono, e a lista mostra o selo 'dono' nele"
Confirm-Step "a aba agora mostra 'Sair do servidor', sem 'Transferir' nem 'Moderação'"

Write-Host ""
Write-Host "4. O rui te nomeia moderador. Deixe a aba Servidor aberta e olhe." -ForegroundColor Cyan
Read-Host "Enter para nomear" | Out-Null
$rui = Get-Token "rui$sufixo"
$voce = @(@((Invoke-Api GET "/guilds/$g/members" $null $rui).Body) | Where-Object { $_.user.id -ne $ruiId })
$voceId = $voce[0].user.id
$r = Invoke-Api PUT "/guilds/$g/members/$voceId/role" @{ role = "moderator" } $rui
Test-Step "o rui te nomeia moderador (200)" ($r.Status -eq 200) "(status $($r.Status))"
Write-Host "   Clique em 'Moderação', que apareceu."
Confirm-Step "o diálogo mostra 'Expulsar membros' marcado, as caixas desligadas e nenhum botão nos membros"
Write-Host "   Feche o diálogo e as Configurações."

Write-Host ""
Write-Host "5. Botão direito no ícone do servidor > 'Sair do servidor'. Primeiro 'Cancelar'; depois repita e confirme." -ForegroundColor Cyan
Read-Host "Enter depois de sair" | Out-Null
$rui = Get-Token "rui$sufixo"
$membros = @(@((Invoke-Api GET "/guilds/$g/members" $null $rui).Body) | Where-Object { $_.user.id -eq $voceId })
Test-Step "você saiu do servidor na API" ($membros.Count -eq 0)
Confirm-Step "o 'Cancelar' não saiu, e o 'Sair' tirou o servidor da barra"

Write-Host ""
Write-Host "Parte 2: entrar, sair e excluir" -ForegroundColor Cyan
Write-Host "6. Crie outro servidor no app; nele, clique em 'Convite', escolha 'Com prazo' e 'Sem limite', gere e copie o código. Deixe-o aberto."
$codigo = Read-Host "Cole o código do convite"
$rui = Get-Token "rui$sufixo"
$seu = (Invoke-Api POST "/invites/$($codigo.Trim())" $null $rui).Body.id
Confirm-Step "o rui$sufixo apareceu na lista de membros sozinho"
Read-Host "Enter para o rui sair" | Out-Null
$r = Invoke-Api DELETE "/guilds/$seu/members/@me" $null (Get-Token "rui$sufixo")
Test-Step "o rui sai (204)" ($r.Status -eq 204) "(status $($r.Status))"
Confirm-Step "o rui$sufixo sumiu da lista de membros sozinho"
Write-Host "   Botão direito no ícone dele > 'Excluir servidor'. Primeiro 'Cancelar'; depois repita e confirme."
Read-Host "Enter depois de excluir" | Out-Null
$r = Invoke-Api POST "/invites/$($codigo.Trim())" $null (Get-Token "rui$sufixo")
Test-Step "o convite do servidor excluído não vale mais (404)" ($r.Status -eq 404) "(status $($r.Status))"
Confirm-Step "o 'Cancelar' não excluiu, e o 'Excluir' tirou o servidor da barra"

New-User "dona$sufixo" | Out-Null
$dona = Get-Token "dona$sufixo"
$outro = (Invoke-Api POST "/guilds" @{ name = "Da dona $sufixo" } $dona).Body
$convite = New-Invite $outro.id $dona
Write-Host ""
Write-Host "7. Entre no servidor da dona pelo convite:" -ForegroundColor Cyan
Write-Host "   $convite" -ForegroundColor Yellow
Read-Host "Enter quando estiver nele" | Out-Null
Confirm-Step "botão direito no ícone dele mostra 'Sair do servidor', sem 'Excluir'"
Write-Host "   Agora a dona exclui o servidor. Olhe o app."
Read-Host "Enter para excluir" | Out-Null
$r = Invoke-Api DELETE "/guilds/$($outro.id)" $null (Get-Token "dona$sufixo")
Test-Step "a dona exclui o servidor (204)" ($r.Status -eq 204) "(status $($r.Status))"
Confirm-Step "apareceu o aviso 'O servidor Da dona $sufixo foi excluído pelo dono.' e ele saiu da barra"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nOpções do servidor no app desktop (governanca 07) OK." -ForegroundColor Green
