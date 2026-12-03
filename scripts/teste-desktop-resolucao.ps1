# Teste de resiliência do app desktop a mudanças de tela (issue 10, desktop-ajustes): com o app
# aberto, troca de resolução, de escala, de monitor e de tamanho da janela, conferindo em cada
# caso que o clique cai onde o elemento aparece.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-resolucao.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-resolucao.ps1 -Api http://127.0.0.1:3001
#
# As trocas de resolução e de escala são suas, em Configurações do Windows > Sistema > Tela. No
# fim, o script mostra o que o app registrou no log (escala, tamanho e posição da janela, e cada
# clique) para cruzar com as falhas.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
    Add-Content -Path $script:marcas -Value "$(Get-Date -Format o) | $Pergunta | $($resposta.Trim())"
}

# O mesmo roteiro de cliques depois de cada mudança.
function Test-Clicks([string]$Depois) {
    Write-Host "   Depois de $($Depois):"
    Write-Host "   - clique no meio da caixa 'Mensagem (Enter envia)' e digite algo;"
    Write-Host "   - clique no + ao lado de Amigos (abre 'Adicionar amigo'), clique no campo dele e feche com Cancelar;"
    Write-Host "   - clique com o botão direito num servidor (abre o menu) e feche com Esc ou clicando fora."
    Confirm-Step "depois de $Depois, cada clique pegou exatamente onde o elemento aparece"
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
$env:CALL_API_URL = $Api
$log = Join-Path $env:APPDATA "Call\log.txt"
$script:marcas = Join-Path $env:TEMP "call-teste-resolucao.txt"
Set-Content -Path $script:marcas -Value ""
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

Write-Host "1. Entre com a sua conta, abra um servidor e um canal de texto." -ForegroundColor Cyan
Read-Host "Enter quando estiver no canal" | Out-Null
Test-Clicks "abrir, sem mudar nada"

Write-Host ""
Write-Host "2. Troque a resolução da tela para uma MENOR (Configurações > Sistema > Tela), mantendo." -ForegroundColor Cyan
Read-Host "Enter quando tiver trocado" | Out-Null
Test-Clicks "diminuir a resolução"
Write-Host "   Volte para a resolução original."
Read-Host "Enter quando tiver voltado" | Out-Null
Test-Clicks "voltar a resolução"

Write-Host ""
Write-Host "3. Troque a escala (Configurações > Sistema > Tela > Escala) para 125 %, depois 150 % e 175 %." -ForegroundColor Cyan
foreach ($escala in "125 %", "150 %", "175 %") {
    Read-Host "Enter com a escala em $escala" | Out-Null
    Test-Clicks "pôr a escala em $escala"
}
Write-Host "   Volte para a escala original."
Read-Host "Enter quando tiver voltado" | Out-Null
Test-Clicks "voltar a escala"

Write-Host ""
Write-Host "4. A janela: maximize, restaure e arraste a borda até o tamanho mínimo." -ForegroundColor Cyan
Read-Host "Enter quando tiver feito os três" | Out-Null
Test-Clicks "maximizar, restaurar e encolher"

Write-Host ""
Write-Host "5. Minimize o app, troque a resolução e restaure o app." -ForegroundColor Cyan
Read-Host "Enter quando tiver restaurado" | Out-Null
Test-Clicks "trocar a resolução com o app minimizado"
Write-Host "   Volte para a resolução original."
Read-Host "Enter quando tiver voltado" | Out-Null

Write-Host ""
Write-Host "6. Abra o + ao lado de Amigos e, com o diálogo aberto, troque a escala." -ForegroundColor Cyan
Read-Host "Enter quando tiver trocado" | Out-Null
Confirm-Step "com a escala trocada, o clique no campo e no Cancelar do diálogo aberto pegou no lugar"
Write-Host "   Volte para a escala original."
Read-Host "Enter quando tiver voltado" | Out-Null

Write-Host ""
$doisMonitores = (Read-Host "7. Você tem um segundo monitor com escala diferente? (s/n)").Trim() -eq "s"
if ($doisMonitores) {
    Write-Host "   Arraste a janela do Call para o outro monitor." -ForegroundColor Cyan
    Read-Host "Enter quando tiver movido" | Out-Null
    Test-Clicks "mover para o outro monitor"
    Write-Host "   Traga a janela de volta."
    Read-Host "Enter quando tiver trazido" | Out-Null
    Test-Clicks "voltar para o primeiro monitor"
}

Write-Host ""
Write-Host "O que o app registrou (cole isto na conversa se algum passo falhou):" -ForegroundColor Cyan
Get-Content $log -Encoding UTF8 |
    Where-Object { $_ -match "janela:|clique " } |
    Select-Object -Last 400
Write-Host "`nSuas respostas, com a hora de cada uma:" -ForegroundColor Cyan
Get-Content $script:marcas | Where-Object { $_ }

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nResiliência a mudanças de tela (desktop-ajustes 10) OK." -ForegroundColor Green
