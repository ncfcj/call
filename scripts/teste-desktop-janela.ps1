# Teste da issue 08 (desktop-ajustes): a janela do app tem um tamanho mínimo (960×600) em que
# tudo continua visível.
#
# Uso (por padrão contra a produção, que tem o LiveKit):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-janela.ps1

param([string]$Api = "https://call-70hr.onrender.com")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Compilando o app..."
cargo build -q -p call-desktop
if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }
Write-Host ""
Write-Host "O app vai abrir. Faça os passos abaixo e feche a janela para responder." -ForegroundColor Cyan
Write-Host "  1. Na tela de entrada, encolha a janela ao máximo pelo canto: o formulário aparece inteiro."
Write-Host "  2. Entre, abra um canal de texto e entre num canal de voz."
Write-Host "  3. Encolha de novo ao máximo, pela borda direita, pela de baixo e pelo canto."
Write-Host "  4. Com a janela no mínimo, abra a engrenagem (Configurações), veja as abas Áudio e Sobre e feche."
$env:CALL_API_URL = $Api
cargo run -q -p call-desktop

$itens = @(
    "a janela para de encolher num tamanho ainda confortável (não some nem vira uma tira)",
    "no mínimo, a tela de entrada aparece inteira",
    "no mínimo, as mensagens, o campo de digitar e a lista de membros aparecem",
    "no mínimo, o painel de voz embaixo dos canais aparece inteiro, com os botões",
    "no mínimo, as Configurações cabem inteiras nas duas abas, com o 'Fechar' visível"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nIssue 08 (tamanho mínimo da janela) OK." -ForegroundColor Green
