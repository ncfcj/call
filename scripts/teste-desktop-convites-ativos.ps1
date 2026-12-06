# Teste da lista de convites ativos no app desktop (convites 03): a lista no diálogo de Convite,
# as entradas usadas e revogar. Gerar e usar convites é o scripts\teste-desktop-convites.ps1.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-convites-ativos.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-convites-ativos.ps1 -Api http://127.0.0.1:3001

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

function Get-Token([string]$Nome) {
    (Invoke-Api POST "/auth/login" @{ username = $Nome; password = "senha-forte-1" }).Body.access_token
}

function Join-Convite([string]$Nome, [string]$Codigo) {
    (Invoke-Api POST "/invites/$($Codigo.Trim())" $null (Get-Token $Nome)).Status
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
foreach ($nome in "rui", "lia") { New-User "$nome$sufixo" | Out-Null }

Write-Host "1. Entre com a sua conta, crie um servidor e clique em 'Convite'." -ForegroundColor Cyan
Write-Host "   Gere um 'Uso único'. Depois escolha 'Com prazo', '1 hora' e 'Sem limite', e gere outro."
Confirm-Step "embaixo, em CONVITES ATIVOS, aparecem os dois: o de 1 hora em cima (vence antes) e o de uso único embaixo"
$codigo = Read-Host "Cole o código do convite de 1 hora (o 'Copiar' da linha dele)"
Test-Step "a lia entra com ele (200)" ((Join-Convite "lia$sufixo" $codigo) -eq 200)
Write-Host "   Feche o diálogo e abra de novo."
Confirm-Step "a linha do de 1 hora diz '1 entrada, sem limite · vale até ...'"

Write-Host ""
Write-Host "2. Clique em 'Revogar' na linha do de 1 hora." -ForegroundColor Cyan
Confirm-Step "apareceu o aviso verde 'Convite revogado' e a linha sumiu; o de uso único continua"
Test-Step "o rui é barrado pelo convite revogado (404)" ((Join-Convite "rui$sufixo" $codigo) -eq 404)
Write-Host "   Feche o diálogo e abra de novo."
Confirm-Step "o revogado não voltou para a lista"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nLista de convites ativos (convites 03) OK." -ForegroundColor Green
