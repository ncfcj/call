# Teste funcional do nome de login separado do nome público (.scratch/nome-de-login).
#
# Dois robôs pela API, sem o app: cadastra com login e nome público diferentes, entra pelo login
# (e não pelo nome público), pede amizade pelo nome público (e não pelo login) e confere que o
# login não aparece para o amigo. Cada passo imprime OK ou FALHOU.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-nome-de-login.ps1

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$sufixo = Get-Random -Maximum 99999
$ana = "ana$sufixo"
$bia = "bia$sufixo"

Write-Host "Cadastro"
$tokenAna = New-User $ana
$tokenBia = New-User $bia
$r = Invoke-Api POST "/auth/register" @{ login = "igual$sufixo"; username = "igual$sufixo"; display_name = "X"; password = "senha-forte-1"; invite_code = $env:CALL_INVITE_CODE }
Test-Step "o login igual ao nome público é recusado (422)" ($r.Status -eq 422) "(status $($r.Status))"
$r = Invoke-Api POST "/auth/register" @{ login = (Get-LoginName $ana); username = "outro$sufixo"; display_name = "X"; password = "senha-forte-1"; invite_code = $env:CALL_INVITE_CODE }
Test-Step "um login repetido é recusado (409)" ($r.Status -eq 409) "(status $($r.Status))"

Write-Host "`nEntrada"
$r = Invoke-Api POST "/auth/login" @{ login = (Get-LoginName $ana); password = "senha-forte-1" }
Test-Step "entra pelo login" ($r.Status -eq 200) "(status $($r.Status))"
Test-Step "a resposta traz o nome público" ($r.Body.user.username -eq $ana) "($($r.Body.user.username))"
$r = Invoke-Api POST "/auth/login" @{ login = $ana; password = "senha-forte-1" }
Test-Step "o nome público não entra (401)" ($r.Status -eq 401) "(status $($r.Status))"

Write-Host "`nAmizade"
$r = Invoke-Api POST "/friends/requests" @{ username = (Get-LoginName $bia) } $tokenAna
Test-Step "pelo login, a pessoa não é achada (404)" ($r.Status -eq 404) "(status $($r.Status))"
$r = Invoke-Api POST "/friends/requests" @{ username = $bia } $tokenAna
Test-Step "pede amizade pelo nome público" ($r.Status -eq 201) "(status $($r.Status))"
$r = Invoke-Api GET "/friends" $null $tokenBia
$texto = $r.Body | ConvertTo-Json -Compress -Depth 5
Test-Step "a bia vê o pedido da ana pelo nome público" ($texto -like "*`"$ana`"*") $texto
Test-Step "o login da ana não aparece para a bia" (-not ($texto -like "*$(Get-LoginName $ana)*")) $texto

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Tudo certo." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
