# Teste da issue 01 do limiar do microfone: abaixo do limiar, o microfone não manda nada.
#
# Ainda não há tela: o script põe `input_mode=voz,manual,-40` no %APPDATA%\Call\config.txt,
# abre o app e, no fim, devolve o arquivo como estava.
#
# Uso (por padrão contra a produção, que tem o LiveKit), com o app fechado:
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-limiar.ps1
#
# Precisa de alguém ouvindo no mesmo canal de voz (a web no celular, ou outra pessoa), com fone.

param([string]$Api = "https://call-70hr.onrender.com", [int]$Limiar = -40)

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

if (Get-Process call-desktop -ErrorAction SilentlyContinue) { throw "feche o app antes (ele regrava o config.txt ao sair)" }
$config = Join-Path $env:APPDATA "Call\config.txt"
$original = if (Test-Path $config) { [IO.File]::ReadAllText($config) } else { $null }
$linhas = @(if ($original) { $original -split "`n" | Where-Object { $_ -and $_ -notmatch "^input_mode=" } })
New-Item -ItemType Directory -Force (Split-Path $config) | Out-Null
[IO.File]::WriteAllText($config, ((@($linhas) + "input_mode=voz,manual,$Limiar") -join "`n") + "`n")

try {
    Write-Host "Acordando a API (o Render free pode levar um minuto)..."
    $health = Invoke-Api GET "/health"
    if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
    Write-Host "Compilando o app..."
    cargo build -q -p call-desktop
    if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }
    $env:CALL_API_URL = $Api
    $exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
    Start-Process $exe | Out-Null
    Write-Host "O app abriu na janela 'Call' com o limiar em $Limiar dB."

    Write-Host ""
    Write-Host "1. Entre num canal de voz sem o Push-to-Talk; quem ouve entra no mesmo canal." -ForegroundColor Cyan
    Read-Host "Enter quando estiverem os dois na chamada"
    $itens = @(
        "digitando no teclado e respirando perto do microfone, quem ouve não escuta nada",
        "falando em voz normal, quem ouve escuta tudo, sem cortar o começo das frases",
        "o fim das frases não é cortado (a porta espera um pouco antes de fechar)",
        "o 'Mudo' continua cortando tudo, mesmo falando alto"
    )
    foreach ($item in $itens) {
        $resposta = Read-Host "Confere: $($item)? (s/n)"
        Test-Step $item ($resposta -eq "s")
    }
    Read-Host "`nFeche o app e dê Enter (o config.txt volta como estava)"
} finally {
    if ($null -eq $original) { Remove-Item $config -ErrorAction SilentlyContinue } else { [IO.File]::WriteAllText($config, $original) }
}

Write-Host "Agora rode scripts\teste-desktop-chiado.ps1 e scripts\teste-desktop-ptt.ps1: sem a linha, tudo fica como antes."
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nIssue 01 do limiar OK." -ForegroundColor Green
