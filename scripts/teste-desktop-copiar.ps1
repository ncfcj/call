# Teste da issue 02 (desktop-ajustes): selecionar e copiar o texto das mensagens no app desktop.
#
# Uso (com a API rodando; por padrão a local):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-copiar.ps1
#
# Precisa de um canal de texto com algumas mensagens (mande umas antes, se estiver vazio).

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
Write-Host ""
Write-Host "O app vai abrir. Faça os passos abaixo e feche a janela para responder." -ForegroundColor Cyan
Write-Host "  1. Num canal com mensagens, arraste o mouse sobre parte de uma mensagem: o trecho fica marcado."
Write-Host "  2. Ctrl+C e cole no Bloco de Notas: sai só o trecho marcado."
Write-Host "  3. Duplo clique numa palavra marca a palavra; clique triplo, a linha. Ctrl+C copia."
Write-Host "  4. Com o texto marcado, digite, apague (Backspace) e cole (Ctrl+V): a mensagem não muda."
Write-Host "  5. Com o mouse sobre as mensagens, gire a roda: a lista continua rolando."
Write-Host "  6. Clique na caixa de mensagem, escreva e aperte Enter: o envio continua igual."
$env:CALL_API_URL = $Api
cargo run -q -p call-desktop

$itens = @(
    "arrastar marca um trecho da mensagem",
    "Ctrl+C copia só o trecho marcado",
    "duplo clique marca a palavra e clique triplo a linha",
    "digitar, apagar ou colar não muda a mensagem",
    "a roda do mouse rola a lista sobre as mensagens",
    "mandar mensagem continua funcionando"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nIssue 02 (copiar mensagens) OK." -ForegroundColor Green
