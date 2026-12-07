# Teste da resolução escolhida por quem assiste (issue 02 de .scratch\tela-melhorias): o host
# publica três camadas, e quem assiste escolhe entre elas no botão ao lado de "Parar de assistir".
#
# Precisa de dois PCs (ou duas pessoas) com esta versão. No PC de quem transmite:
#   powershell -ExecutionPolicy Bypass -File scripts\teste-tela-resolucao.ps1 -Transmite
# No PC de quem assiste (o teste é feito aqui):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-tela-resolucao.ps1

param([string]$Api = "https://callserver.com.br", [switch]$Transmite)

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Conferindo a API..."
$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app..."
cargo build -q -p call-desktop
if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }

$env:CALL_API_URL = $Api
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta)."
$log = Join-Path $env:APPDATA "Call\log.txt"

if ($Transmite) {
    Write-Host ""
    Write-Host "Entre no canal de voz e compartilhe a tela inteira em 4K 60fps (ela sai na resolução da tela)." -ForegroundColor Cyan
    Read-Host "Enter com a tela no ar"
    $linha = Get-Content $log -Tail 2000 | Where-Object { $_ -match "tela: fonte" } | Select-Object -Last 1
    Write-Host "Log: $linha"
    Test-Step "o log diz o tamanho publicado" ([string]$linha -match "tela: fonte \d+x\d+, compartilhando em \d+x\d+")
    Write-Host "Deixe no ar e abra o Gerenciador de Tarefas: anote a CPU do call-desktop enquanto o outro PC testa."
    Read-Host "Enter quando o outro PC terminar"
    $resposta = Read-Host "Confere: a CPU ficou parecida com a da v0.21 (sem saltar ao trocar a resolução do outro lado)? (s/n)"
    Test-Step "a CPU do host não disparou com as camadas" ($resposta -eq "s")
} else {
    Write-Host ""
    Write-Host "1. Entre no mesmo canal de voz e assista à tela de quem transmite." -ForegroundColor Cyan
    Read-Host "Enter vendo a tela"
    $antes = @(
        "ao lado de 'Parar de assistir' há um botão com a resolução que chega (ex.: '1440p')",
        "clicando nele, o menu diz 'Vendo em ...p · host em ...p' e lista Automática e três resoluções, a maior igual à do host"
    )
    foreach ($item in $antes) {
        $resposta = Read-Host "Confere: $($item)? (s/n)"
        Test-Step $item ($resposta -eq "s")
    }

    Write-Host ""
    Write-Host "2. Escolha a do meio (metade da do host)." -ForegroundColor Cyan
    Read-Host "Enter alguns segundos depois"
    $linha = Get-Content $log -Tail 2000 | Where-Object { $_ -match "tela: pedindo a camada" } | Select-Object -Last 1
    Write-Host "Log: $linha"
    Test-Step "o log diz a camada pedida" ([string]$linha -match "pedindo a camada Medium")
    $meio = @(
        "o botão passou a mostrar a do meio (ex.: '720p') e a imagem ficou mais suave",
        "no menu, a do meio está marcada"
    )
    foreach ($item in $meio) {
        $resposta = Read-Host "Confere: $($item)? (s/n)"
        Test-Step $item ($resposta -eq "s")
    }

    Write-Host ""
    Write-Host "3. Escolha a menor; depois a maior; depois Automática. Na tela cheia, o botão aparece no HUD." -ForegroundColor Cyan
    Read-Host "Enter ao terminar"
    $volta = @(
        "a menor chegou (o botão mostrou um quarto da do host)",
        "a maior e a Automática voltaram à resolução do host",
        "na tela cheia, o botão e o menu funcionam igual"
    )
    foreach ($item in $volta) {
        $resposta = Read-Host "Confere: $($item)? (s/n)"
        Test-Step $item ($resposta -eq "s")
    }
}

if ($script:falhas -gt 0) {
    Write-Host "`n$($script:falhas) falha(s). Mande o $log (as linhas 'tela:')." -ForegroundColor Red
    exit 1
}
Write-Host "`nResolução por quem assiste OK. Rode também scripts\teste-compartilhamento-de-tela.ps1." -ForegroundColor Green
