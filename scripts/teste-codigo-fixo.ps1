# Teste funcional da issue 02 dos convites: o código fixo de cada servidor foi aposentado.
#
# Só um convite gerado (pelo dono ou por um moderador) dá entrada. O servidor ainda manda o campo
# `invite_code`, sempre vazio, para os apps antigos não quebrarem.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-codigo-fixo.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-codigo-fixo.ps1 -Api http://127.0.0.1:3001

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$sufixo = Get-Random -Maximum 99999
Write-Host "API: $Api   (sufixo dos usuários: $sufixo)`n"

Write-Host "Preparação"
$ana = New-User "ana$sufixo"
$bia = New-User "bia$sufixo"
$caio = New-User "caio$sufixo"

Write-Host "`nCódigo fixo"
$r = Invoke-Api POST "/guilds" @{ name = "Sem código fixo" } $ana
Test-Step "ana cria o servidor" ($r.Status -eq 201)
$g = $r.Body.id
Test-Step "o servidor criado vem com invite_code vazio" ($r.Body.invite_code -eq "")
$r = Invoke-Api GET "/users/@me/guilds" $null $ana
Test-Step "a lista de servidores também" (@($r.Body | Where-Object { $_.invite_code -ne "" }).Count -eq 0)
$r = Invoke-Api POST "/invites/" $null $bia
Test-Step "entrar com o código vazio não funciona" ($r.Status -eq 404 -or $r.Status -eq 405) "(status $($r.Status))"

Write-Host "`nConvite gerado"
$r = Invoke-Api POST "/guilds/$g/invites" @{ expires_in = "7d" } $bia
Test-Step "quem não é membro não gera convite (404)" ($r.Status -eq 404) "(status $($r.Status))"
$convite = New-Invite $g $ana
$r = Invoke-Api POST "/invites/$convite" $null $bia
Test-Step "bia entra pelo convite gerado" ($r.Status -eq 200 -and $r.Body.id -eq $g)
Test-Step "e o servidor volta com invite_code vazio" ($r.Body.invite_code -eq "")
$r = Invoke-Api POST "/guilds/$g/invites" @{ expires_in = "7d" } $bia
Test-Step "bia, membro comum, não gera convite (403)" ($r.Status -eq 403) "(status $($r.Status))"
$r = Invoke-Api POST "/invites/$convite" $null $caio
Test-Step "caio entra pelo mesmo convite (sem limite)" ($r.Status -eq 200)

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Tudo certo." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
