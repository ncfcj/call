# Teste da issue 07 de governanca no app desktop: o menu do botão direito no ícone do servidor,
# a aba Servidor das Configurações, sair, excluir e passar a titularidade.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-servidor.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-servidor.ps1 -Api http://127.0.0.1:3001
#
# Você (no app) e dois robôs, o rui e a dona.
# Parte 1: você cria um servidor, liga um interruptor e passa o servidor para o rui; ele te
# nomeia moderador, e você sai pelo menu do ícone.
# Parte 2: você exclui um servidor seu pelo menu, e a dona exclui o dela com você dentro.
# Em cada passo, o script confere a API e pergunta o que você viu.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

# Os ids dos servidores de `$Token`, sempre como lista.
function Get-Servidores($Token) {
    return , @(@((Invoke-Api GET "/users/@me/guilds" $null $Token).Body) | ForEach-Object { $_.id })
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
$env:CALL_API_URL = $Api
# O exe direto, noutra janela: um Ctrl+C no script não fecha o app junto.
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

$sufixo = Get-Random -Maximum 99999
$rui = New-User "rui$sufixo"
$ruiId = (Invoke-Api GET "/users/@me" $null $rui).Body.id

Write-Host "Parte 1: você é o dono" -ForegroundColor Cyan
Write-Host "1. No app, entre com a sua conta e crie um servidor (o + na barra). Copie o convite dele."
$codigo = Read-Host "Cole o código do convite"
$guild = (Invoke-Api POST "/invites/$($codigo.Trim())" $null $rui).Body
$g = $guild.id
Test-Step "o rui entrou em '$($guild.name)'" ((Get-Servidores $rui) -contains $g)
Write-Host "   Clique no ícone do servidor para recarregar a lista de membros."
Write-Host "   Depois, botão direito no ícone do servidor."
Confirm-Step "o menu mostra 'Configurações do servidor', 'Transferir titularidade' e 'Excluir servidor'"

Write-Host ""
Write-Host "2. No menu, 'Configurações do servidor'. Na aba Servidor, em MODERAÇÃO, ligue 'Expulsar membros'." -ForegroundColor Cyan
Read-Host "Enter depois de ligar" | Out-Null
Test-Step "o interruptor ligou na API" ((Invoke-Api GET "/guilds/$g" $null $rui).Body.moderation.kick -eq $true)
Confirm-Step "a aba mostra 'Excluir servidor', TRANSFERIR TITULARIDADE e MODERAÇÃO"

Write-Host ""
Write-Host "3. Em TRANSFERIR TITULARIDADE, escolha o rui$sufixo e clique em 'Transferir'. Primeiro 'Cancelar'; depois repita e confirme." -ForegroundColor Cyan
Read-Host "Enter depois de transferir" | Out-Null
Test-Step "o rui é o dono na API" ((Invoke-Api GET "/guilds/$g" $null $rui).Body.owner_id -eq $ruiId)
Confirm-Step "apareceu o aviso de que o rui$sufixo agora é o dono, e a lista mostra o selo 'dono' nele"
Confirm-Step "a aba agora mostra 'Sair do servidor', sem TRANSFERIR nem MODERAÇÃO"

Write-Host ""
Write-Host "4. O rui te nomeia moderador. Olhe a aba Servidor." -ForegroundColor Cyan
Read-Host "Enter para nomear" | Out-Null
$voce = @(@((Invoke-Api GET "/guilds/$g/members" $null $rui).Body) | Where-Object { $_.user.id -ne $ruiId })
$voceId = $voce[0].user.id
$r = Invoke-Api PUT "/guilds/$g/members/$voceId/role" @{ role = "moderator" } $rui
Test-Step "o rui te nomeia moderador (200)" ($r.Status -eq 200) "(status $($r.Status))"
Write-Host "   Feche e abra as Configurações de novo, na aba Servidor."
Confirm-Step "a MODERAÇÃO aparece, com 'Expulsar membros' marcado e as caixas desligadas"
Write-Host "   Feche as Configurações."

Write-Host ""
Write-Host "5. Botão direito no ícone do servidor > 'Sair do servidor'. Primeiro 'Cancelar'; depois repita e confirme." -ForegroundColor Cyan
Read-Host "Enter depois de sair" | Out-Null
$membros = @(@((Invoke-Api GET "/guilds/$g/members" $null $rui).Body) | Where-Object { $_.user.id -eq $voceId })
Test-Step "você saiu do servidor na API" ($membros.Count -eq 0)
Confirm-Step "o 'Cancelar' não saiu, e o 'Sair' tirou o servidor da barra"

Write-Host ""
Write-Host "Parte 2: excluir" -ForegroundColor Cyan
Write-Host "6. Crie outro servidor no app e copie o convite dele."
$codigo = Read-Host "Cole o código do convite"
$seu = (Invoke-Api POST "/invites/$($codigo.Trim())" $null $rui).Body.id
Write-Host "   Botão direito no ícone dele > 'Excluir servidor'. Primeiro 'Cancelar'; depois repita e confirme."
Read-Host "Enter depois de excluir" | Out-Null
Test-Step "o servidor sumiu para o rui" (-not ((Get-Servidores $rui) -contains $seu))
Confirm-Step "o 'Cancelar' não excluiu, e o 'Excluir' tirou o servidor da barra"

$dona = New-User "dona$sufixo"
$outro = (Invoke-Api POST "/guilds" @{ name = "Da dona $sufixo" } $dona).Body
Write-Host ""
Write-Host "7. Entre no servidor da dona pelo convite:" -ForegroundColor Cyan
Write-Host "   $($outro.invite_code)" -ForegroundColor Yellow
Read-Host "Enter quando estiver nele" | Out-Null
Confirm-Step "botão direito no ícone dele mostra 'Sair do servidor', sem 'Excluir' nem 'Transferir'"
Write-Host "   Agora a dona exclui o servidor. Olhe o app."
Read-Host "Enter para excluir" | Out-Null
$r = Invoke-Api DELETE "/guilds/$($outro.id)" $null $dona
Test-Step "a dona exclui o servidor (204)" ($r.Status -eq 204) "(status $($r.Status))"
Confirm-Step "apareceu o aviso 'O servidor Da dona $sufixo foi excluído pelo dono.' e ele saiu da barra"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nOpções do servidor no app desktop (governanca 07) OK." -ForegroundColor Green
