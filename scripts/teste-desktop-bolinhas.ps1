# Teste da issue 09 (desktop-ajustes): quem está na voz aparece com a bolinha de foto, como na web.
#
# Uso (por padrão contra a produção, que tem o LiveKit):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-bolinhas.ps1
#
# Precisa de alguém no mesmo canal de voz (a web no celular, ou outra pessoa), para comparar.

param([string]$Api = "https://call-70hr.onrender.com")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Compilando o app..."
cargo build -q -p call-desktop
if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }
Write-Host ""
Write-Host "O app vai abrir. Faça os passos abaixo e feche a janela para responder." -ForegroundColor Cyan
Write-Host "  1. Entre num canal de voz; a outra pessoa entra no mesmo canal (de preferência pela web, para comparar)."
Write-Host "  2. Falem um de cada vez; depois, um dos dois liga o 'Mudo' e o outro o 'Sem som'."
Write-Host "  3. Clique com o botão direito no nome da outra pessoa na lista do canal."
$env:CALL_API_URL = $Api
cargo run -q -p call-desktop

$itens = @(
    "cada pessoa aparece embaixo do canal com uma bolinha cinza antes do nome, como na web",
    "a bolinha de quem fala ganha um anel verde, que apaga quando para de falar",
    "quem está mudo ou sem som fica com o nome em cinza e 'mudo' ou 'sem som' ao lado",
    "o botão direito no nome da outra pessoa continua abrindo o volume dela"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nIssue 09 (bolinhas na voz) OK." -ForegroundColor Green
