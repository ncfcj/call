# Teste da issue 04 de governanca: restringir quem escreve ou modifica num canal de texto.
#
# Passa pelo fluxo real contra o servidor rodando: a ana cria o servidor, a bia (moderadora), o
# caio e a duda entram. A ana restringe o cargo de membro no # geral; o caio não escreve ali, mas
# escreve noutro canal; a duda é restringida como pessoa; promover o caio tira a restrição do cargo.
# A bia, com o interruptor, restringe membros, mas não mexe no que o dono fez para os moderadores.
# Cada passo imprime OK ou FALHOU.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-restricoes.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-restricoes.ps1 -Api http://127.0.0.1:3000

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$sufixo = Get-Random -Maximum 99999
Write-Host "API: $Api   (sufixo dos usuários: $sufixo)`n"

Write-Host "Usuários e servidor"
$ana = New-User "ana$sufixo"
$bia = New-User "bia$sufixo"
$caio = New-User "caio$sufixo"
$duda = New-User "duda$sufixo"
$biaId = (Invoke-Api GET "/users/@me" $null $bia).Body.id
$caioId = (Invoke-Api GET "/users/@me" $null $caio).Body.id
$dudaId = (Invoke-Api GET "/users/@me" $null $duda).Body.id
$guild = (Invoke-Api POST "/guilds" @{ name = "Restrições" } $ana).Body
$g = $guild.id
$convite = New-Invite $g $ana
foreach ($t in @($bia, $caio, $duda)) { Invoke-Api POST "/invites/$convite" $null $t | Out-Null }
Invoke-Api PUT "/guilds/$g/members/$biaId/role" @{ role = "moderator" } $ana | Out-Null
$geral = (@((Invoke-Api GET "/guilds/$g/channels" $null $ana).Body) | Where-Object { $_.kind -eq "text" })[0].id
$avisos = (Invoke-Api POST "/guilds/$g/channels" @{ name = "avisos"; kind = "text" } $ana).Body.id

function Write-Msg($Token, $Canal) {
    return (Invoke-Api POST "/channels/$Canal/messages" @{ content = "oi" } $Token).Status
}

# O canal como `$Token` o vê em GET /guilds/{id}/channels.
function Get-Canal($Token, $Canal) {
    return @((Invoke-Api GET "/guilds/$g/channels" $null $Token).Body) | Where-Object { $_.id -eq $Canal }
}

function Set-Restricoes($Token, $Canal, $Lista) {
    # Um array de um item só vira objeto no ConvertTo-Json do PowerShell 5.1: o -InputObject evita.
    $req = [System.Net.HttpWebRequest]::Create("$Api/channels/$Canal/restrictions")
    $req.Method = "PUT"
    $req.Headers.Add("Authorization", "Bearer $Token")
    $req.ContentType = "application/json; charset=utf-8"
    $bytes = [System.Text.Encoding]::UTF8.GetBytes((ConvertTo-Json -InputObject @($Lista) -Compress -Depth 5))
    $stream = $req.GetRequestStream()
    $stream.Write($bytes, 0, $bytes.Length)
    $stream.Close()
    try { $res = $req.GetResponse() } catch [System.Net.WebException] { $res = $_.Exception.Response }
    $status = [int]$res.StatusCode
    $res.Close()
    return $status
}

$membros = @{ target = @{ role = "member" }; deny_send = $true; deny_modify = $false }
$mods = @{ target = @{ role = "moderator" }; deny_send = $true; deny_modify = $false }

Write-Host "`nCargo restrito"
Test-Step "a ana restringe o cargo de membro no # geral (200)" ((Set-Restricoes $ana $geral @($membros)) -eq 200)
Test-Step "o caio não escreve no # geral (403)" ((Write-Msg $caio $geral) -eq 403)
Test-Step "o # geral vem com can_send falso para o caio" (-not (Get-Canal $caio $geral).can_send)
Test-Step "o caio escreve no # avisos (201)" ((Write-Msg $caio $avisos) -eq 201)
Test-Step "a bia (moderadora) escreve no # geral (201)" ((Write-Msg $bia $geral) -eq 201)
Test-Step "a ana (dona) escreve no # geral (201)" ((Write-Msg $ana $geral) -eq 201)
$r = Invoke-Api GET "/channels/$geral/messages" $null $caio
Test-Step "o caio continua lendo o # geral (200)" ($r.Status -eq 200)

Write-Host "`nPessoa restrita"
$duda1 = @{ target = @{ user = $dudaId }; deny_send = $true; deny_modify = $true }
Test-Step "a ana restringe a duda no # avisos (200)" ((Set-Restricoes $ana $avisos @($duda1)) -eq 200)
Test-Step "a duda não escreve no # avisos (403)" ((Write-Msg $duda $avisos) -eq 403)
Test-Step "o caio continua escrevendo no # avisos (201)" ((Write-Msg $caio $avisos) -eq 201)

Write-Host "`nCargo muda, restrição muda"
Invoke-Api PUT "/guilds/$g/members/$caioId/role" @{ role = "moderator" } $ana | Out-Null
Test-Step "promovido, o caio escreve no # geral (201)" ((Write-Msg $caio $geral) -eq 201)
Invoke-Api PUT "/guilds/$g/members/$caioId/role" @{ role = "member" } $ana | Out-Null
Test-Step "destituído, o caio volta a não escrever (403)" ((Write-Msg $caio $geral) -eq 403)

Write-Host "`nModeradora"
Test-Step "sem o interruptor, a bia não restringe (403)" ((Set-Restricoes $bia $avisos @($membros)) -eq 403)
Invoke-Api PATCH "/guilds/$g/moderation" @{ restrict_channels = $true } $ana | Out-Null
Test-Step "com ele, a bia não restringe o cargo de moderador (403)" ((Set-Restricoes $bia $avisos @($mods)) -eq 403)
Test-Step "com ele, a bia restringe o cargo de membro no # avisos (200)" ((Set-Restricoes $bia $avisos @($duda1, $membros)) -eq 200)
Test-Step "a ana restringe os moderadores no # avisos (200)" ((Set-Restricoes $ana $avisos @($duda1, $membros, $mods)) -eq 200)
Test-Step "a bia não tira a restrição dos moderadores (403)" ((Set-Restricoes $bia $avisos @($duda1, $membros)) -eq 403)
Test-Step "a bia não escreve no # avisos (403)" ((Write-Msg $bia $avisos) -eq 403)

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Restrições de canal (governanca 04) OK." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
