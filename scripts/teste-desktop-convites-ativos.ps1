# Teste do aviso do convite gerado no app desktop (convites 03): mostra o código e some depois de
# 30 segundos; e o clique fora não fecha mais os diálogos.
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

Write-Host "1. Entre com a sua conta, crie um servidor e clique em 'Convite'. Gere um convite." -ForegroundColor Cyan
$codigo = Read-Host "Cole aqui (Ctrl+V) o que ficou copiado"
$inicio = Get-Date
Confirm-Step "o aviso verde diz 'Convite $($codigo.Trim()) criado e copiado'"
Write-Host "   Clique fora do diálogo, na sombra."
Confirm-Step "nada aconteceu: o diálogo continua aberto"
$falta = 30 - ((Get-Date) - $inicio).TotalSeconds
if ($falta -gt 0) { Write-Host "   Esperando $([int]$falta)s..."; Start-Sleep -Seconds $falta }
Confirm-Step "o aviso sumiu (ficou uns 30 segundos)"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nAviso do convite (convites 03) OK." -ForegroundColor Green
