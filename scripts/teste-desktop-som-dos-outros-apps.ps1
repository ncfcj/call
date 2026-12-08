# Teste do som dos outros apps (issues 13 e 14 de .scratch\desktop-ajustes): na chamada, o Windows não
# abaixa o jogo e a música, mesmo com "Atividade de comunicação" no padrão (reduzir 80%).
#
# Uso (por padrão contra a produção, que tem o LiveKit):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-som-dos-outros-apps.ps1
#
# Precisa de alguém no mesmo canal de voz (a web no celular, ou outra pessoa).

param([string]$Api = "https://callserver.com.br")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Conferindo a API..."
$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app..."
cargo build -q -p call-desktop
if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }

$atual = (Get-ItemProperty "HKCU:\Software\Microsoft\Multimedia\Audio" -ErrorAction SilentlyContinue).UserDuckingPreference
$nomes = @{ 0 = "Silenciar todos os outros sons"; 1 = "Reduzir em 80%"; 2 = "Reduzir em 50%"; 3 = "Não fazer nada" }
$texto = if ($null -eq $atual) { "Reduzir em 80% (o padrão, nunca mudado)" } else { $nomes[[int]$atual] }
Write-Host ""
Write-Host "Hoje a sua 'Atividade de comunicação' está em: $texto" -ForegroundColor Yellow
Write-Host "1. Win+R > mmsys.cpl > aba Comunicações: marque 'Reduzir o volume de outros sons em 80%'" -ForegroundColor Cyan
Write-Host "   e clique em OK. No fim, volte para '$texto'." -ForegroundColor Cyan
Read-Host "Enter depois de aplicar"
Write-Host "2. Ponha uma música ou um jogo com som tocando, num volume que dê para comparar." -ForegroundColor Cyan
Read-Host "Enter com o som tocando"

$env:CALL_API_URL = $Api
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta)."

Write-Host ""
Write-Host "3. Entre num canal de voz com a outra pessoa e conversem um pouco." -ForegroundColor Cyan
Read-Host "Enter quando estiverem os dois na chamada"
$itens = @(
    "a música ou o jogo continua no mesmo volume de antes de entrar na chamada",
    "continua igual enquanto a outra pessoa fala e enquanto você fala",
    "no Mixer de volume do Windows (botão direito no ícone de som), o slider do jogo ou da música não desceu",
    "vocês se ouvem normalmente",
    "saindo e entrando de novo na chamada, a música não abaixa"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

Write-Host ""
Write-Host "Lembre de voltar a 'Atividade de comunicação' para '$texto' (mmsys.cpl > Comunicações)." -ForegroundColor Yellow
if ($script:falhas -gt 0) {
    Write-Host "`n$($script:falhas) falha(s). Mande o $env:APPDATA\Call\log.txt (as linhas 'voz:' e 'Ducking')." -ForegroundColor Red
    exit 1
}
Write-Host "`nSom dos outros apps OK." -ForegroundColor Green
