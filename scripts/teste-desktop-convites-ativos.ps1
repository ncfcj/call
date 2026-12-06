# Teste dos convites ativos e do histórico no app desktop (convites 03): a observação, o convite
# gerado que fica na tela, os ativos com revogar e o histórico de 30 dias. Gerar e usar convites é
# o scripts\teste-desktop-convites.ps1.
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
# Com o Call aberto, o exe fica travado e o build falha: sem isto, abriria o app antigo.
if ($LASTEXITCODE -ne 0) { throw "O build falhou. O Call está aberto? Feche-o e rode de novo." }
$env:CALL_API_URL = $Api
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

$sufixo = Get-Random -Maximum 99999
foreach ($nome in "rui", "lia") { New-User "$nome$sufixo" | Out-Null }

Write-Host "1. Entre com a sua conta, crie um servidor e clique em 'Convite'." -ForegroundColor Cyan
Write-Host "   Em 'Uso único', escreva 'Primo' na Observação e gere. Depois clique em 'Com prazo'."
Confirm-Step "o convite gerado continua na tela depois de clicar em 'Com prazo'"
$unico = Read-Host "Cole o código do convite de uso único"
Write-Host "   Em 'Com prazo', escolha '1 hora' e 'Sem limite', escreva 'Grupo' na Observação e gere."
Confirm-Step "em CONVITES ATIVOS, o de 1 hora está em cima e o de uso único embaixo, cada um com a sua observação"
Confirm-Step "no HISTÓRICO, os dois aparecem com 'Vence em ...', '1 uso' e 'Sem limite', e as observações"
$codigo = Read-Host "Cole o código do convite de 1 hora (o 'Copiar' da linha dele)"
Test-Step "a lia entra com o de 1 hora (200)" ((Join-Convite "lia$sufixo" $codigo) -eq 200)
Test-Step "o rui entra com o de uso único (200)" ((Join-Convite "rui$sufixo" $unico) -eq 200)
Write-Host "   Feche o diálogo e abra de novo."
Confirm-Step "o de uso único saiu de CONVITES ATIVOS e, no HISTÓRICO, está embaixo do de 1 hora, como 'Esgotado'"
Confirm-Step "o de 1 hora diz '1 entrada, sem limite · vale até ...' em CONVITES ATIVOS"

Write-Host ""
Write-Host "2. Clique em 'Revogar' na linha do de 1 hora." -ForegroundColor Cyan
Confirm-Step "apareceu o aviso verde 'Convite revogado', a linha saiu de CONVITES ATIVOS, e no HISTÓRICO ele diz 'Revogado em ...'"
$caio = "caio$sufixo"
New-User $caio | Out-Null
Test-Step "o caio é barrado pelo convite revogado (404)" ((Join-Convite $caio $codigo) -eq 404)
Write-Host "   Feche o diálogo e abra de novo."
Confirm-Step "o revogado continua só no HISTÓRICO, como 'Revogado em ...', com a observação 'Grupo'"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nConvites ativos e histórico (convites 03) OK." -ForegroundColor Green
