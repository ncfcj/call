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
New-User "lia$sufixo" | Out-Null

Write-Host "1. Entre com a sua conta, crie um servidor e clique em 'Convite'." -ForegroundColor Cyan
Write-Host "   Escolha 'Com prazo', '1 hora' e 'Sem limite', escreva 'Grupo' na Observação e gere."
Confirm-Step "apareceu no canto de cima, à direita, o aviso verde 'Convite criado e copiado', e o diálogo não mostra o código"
$codigo = Read-Host "Cole aqui (Ctrl+V) o que ficou copiado"
Test-Step "a lia entra com o código copiado (200)" ((Join-Convite "lia$sufixo" $codigo) -eq 200)

Write-Host ""
Write-Host "2. Clique em 'Convites criados (1)'." -ForegroundColor Cyan
Confirm-Step "abriu um modal por cima, com o convite em CONVITES ATIVOS e no HISTÓRICO, com a observação 'Grupo'"
Write-Host "   Aperte Esc."
Confirm-Step "só o 'Convites criados' fechou; o de gerar continua aberto"
Write-Host "   Clique em 'Uso único' e em 'Com prazo' algumas vezes, e abra 'Convites criados' de novo."
Confirm-Step "o histórico continua lá, inteiro"
Write-Host "   Clique fora, na sombra."
Confirm-Step "de novo, só o 'Convites criados' fechou"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nConvites criados (convites 03) OK." -ForegroundColor Green
