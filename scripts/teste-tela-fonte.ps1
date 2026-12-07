# Teste do teto na fonte (issue 01 de .scratch\tela-melhorias): a transmissão nunca passa da
# resolução da tela ou janela, e os nomes do diálogo de compartilhar não se encostam.
#
# Uso (por padrão contra a produção, que tem o LiveKit):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-tela-fonte.ps1
#
# Precisa de alguém no mesmo canal de voz para assistir (outra pessoa, ou outro PC).

param([string]$Api = "https://call-70hr.onrender.com")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Acordando a API (o Render free pode levar um minuto)..."
$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app..."
cargo build -q -p call-desktop
if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }

$env:CALL_API_URL = $Api
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta)."

Write-Host ""
Write-Host "1. Abra uma aba do navegador com um título comprido e entre num canal de voz com quem vai assistir." -ForegroundColor Cyan
Write-Host "   Clique em compartilhar a tela e vá na aba Janelas." -ForegroundColor Cyan
Read-Host "Enter com o diálogo aberto"
$nomes = @(
    "os nomes compridos terminam em '...' e não encostam no cartão ao lado",
    "passando o mouse num nome cortado, a dica mostra o título inteiro"
)
foreach ($item in $nomes) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

Write-Host ""
Write-Host "2. Escolha a qualidade 4K 60fps e compartilhe a Tela 1." -ForegroundColor Cyan
Read-Host "Enter quando quem assiste estiver vendo"
$log = Join-Path $env:APPDATA "Call\log.txt"
$linha = Get-Content $log -Tail 200 | Where-Object { $_ -match "tela: fonte" } | Select-Object -Last 1
Write-Host "Log: $linha"
Test-Step "o log diz a fonte e o tamanho publicado" ($linha -match "tela: fonte \d+x\d+, compartilhando em \d+x\d+")
$fonte = @(
    "o tamanho publicado no log não passa o da fonte",
    "quem assiste vê a tela nítida, como antes",
    "no botão da sua transmissão > Qualidade, a dica diz 'A fonte é ...' e as qualidades acima dela estão desligadas",
    "a qualidade marcada é a da sua tela (numa tela 1440p, '2K 60fps'; numa 1080p, '1080p 60fps')"
)
foreach ($item in $fonte) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

Write-Host ""
Write-Host "3. Escolha '720p 30fps' no diálogo de qualidade; depois pare e compartilhe uma janela pequena." -ForegroundColor Cyan
Read-Host "Enter quando quem assiste estiver vendo a janela"
$janela = @(
    "a troca para 720p recomeçou a transmissão, mais leve",
    "a janela pequena aparece inteira, sem esticar, e quem assiste a vê"
)
foreach ($item in $janela) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) {
    Write-Host "`n$($script:falhas) falha(s). Mande o $log (as linhas 'tela:')." -ForegroundColor Red
    exit 1
}
Write-Host "`nTeto na fonte OK. Rode também scripts\teste-compartilhamento-de-tela.ps1." -ForegroundColor Green
