# Teste da issue 05 (desktop-ajustes): botão de Configurações, com as seções Áudio e Sobre.
#
# Uso (com a API rodando; por padrão a local):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-configuracoes.ps1

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$versao = (Select-String -Path "$PSScriptRoot\..\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

Write-Host "Compilando o app..."
cargo build -q -p call-desktop
Write-Host ""
Write-Host "O app vai abrir. Faça os passos abaixo e feche a janela para responder." -ForegroundColor Cyan
Write-Host "  1. Entre. Embaixo, ao lado do seu nome, clique em 'Configurações': abre na seção Áudio."
Write-Host "  2. Troque o microfone e a saída, e escolha uma tecla de Push-to-Talk: funciona como antes."
Write-Host "  3. Clique em 'Sobre': mostra 'Call' e 'Versão $versao'."
Write-Host "  4. Clique em 'Fechar'. Depois clique no botão 'Áudio' (ao lado de Microfone e Som): abre as Configurações na seção Áudio."
Write-Host "  5. Feche e abra o app: o microfone, a saída e a tecla escolhidos continuam."
$env:CALL_API_URL = $Api
cargo run -q -p call-desktop

$itens = @(
    "o botão 'Configurações' abre o diálogo na seção Áudio",
    "a seção Áudio troca microfone, saída e Push-to-Talk como antes",
    "a seção Sobre mostra a versão $versao",
    "o botão 'Áudio' abre direto a seção Áudio",
    "as escolhas continuam depois de fechar e abrir o app"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nIssue 05 (configurações gerais) OK." -ForegroundColor Green
