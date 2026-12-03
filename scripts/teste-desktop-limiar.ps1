# Teste do limiar do microfone (issues 01 e 02 de .scratch\limiar-do-microfone): o modo de entrada
# na aba Áudio, a barra de sensibilidade com o medidor e o "Testar microfone".
#
# Uso (por padrão contra a produção, que tem o LiveKit):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-limiar.ps1
#
# A primeira parte é sozinho, com fone. A segunda precisa de alguém ouvindo no mesmo canal de voz
# (a web no celular, ou outra pessoa), também com fone.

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
Write-Host "1. Fora de uma chamada, de fone: engrenagem > Áudio. Em Modo de entrada, 'Detecção de voz'," -ForegroundColor Cyan
Write-Host "   desligue o 'Ajustar automaticamente' e clique em 'Testar microfone'." -ForegroundColor Cyan
Read-Host "Enter quando o teste estiver rodando"
$sozinho = @(
    "o medidor acompanha a voz, e você se ouve no fone",
    "arrastando a barra, dá para deixar o teclado e a respiração cinzas e a fala verde",
    "com a barra assim, digitando você não se ouve, e falando se ouve sem cortar o começo nem o fim",
    "em 'Sempre aberto', você passa a ouvir o teclado também",
    "ligando o 'Ajustar automaticamente' e ficando em silêncio uns 5 s, a barra vai sozinha para um pouco acima do ruído",
    "'Parar o teste' para de tocar o microfone no fone"
)
foreach ($item in $sozinho) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

Write-Host ""
Write-Host "2. Deixe 'Detecção de voz' com a barra onde o teclado fica cinza e entre num canal de voz;" -ForegroundColor Cyan
Write-Host "   quem ouve entra no mesmo canal." -ForegroundColor Cyan
Read-Host "Enter quando estiverem os dois na chamada"
$chamada = @(
    "digitando no teclado, quem ouve não escuta nada",
    "falando em voz normal, quem ouve escuta tudo, sem cortar o começo nem o fim das frases",
    "com as Configurações abertas na chamada, o medidor mostra o microfone e o 'Testar microfone' fica desligado",
    "em 'Sempre aberto', quem ouve passa a escutar o teclado",
    "o 'Mudo' continua cortando tudo, mesmo falando alto",
    "fechando e abrindo o app, o modo e a barra continuam como você deixou"
)
foreach ($item in $chamada) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) {
    Write-Host "`n$($script:falhas) falha(s). Mande o $env:APPDATA\Call\log.txt (as linhas 'voz: modo de entrada')." -ForegroundColor Red
    exit 1
}
Write-Host "`nLimiar do microfone OK. Rode também scripts\teste-desktop-ptt.ps1 e scripts\teste-desktop-chiado.ps1." -ForegroundColor Green
