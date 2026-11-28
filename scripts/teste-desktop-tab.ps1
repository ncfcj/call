# Teste da issue 01 (desktop-ajustes): Tab e Shift+Tab trocam de campo no login e no cadastro,
# e Enter entra como o botão Entrar.
#
# Uso (com a API rodando; por padrão a local):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-tab.ps1
#
# Se o app abrir já logado, clique em Sair antes de começar.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
Write-Host ""
Write-Host "O app vai abrir. Faça os passos abaixo e feche a janela para responder." -ForegroundColor Cyan
Write-Host "  1. Clique no campo Usuário, digite o usuário, aperte Tab e digite a senha."
Write-Host "  2. Aperte Shift+Tab: o foco volta para o Usuário. Tab de novo vai para a Senha."
Write-Host "  3. Na aba Criar conta, Tab passa por Usuário, Nome de exibição, Senha e Código de convite."
Write-Host "  4. Volte para Entrar, preencha, clique numa área vazia da janela (fora dos campos) e aperte Enter: entra."
Write-Host "     Se já entrou, clique em Sair e repita apertando Enter dentro do campo Senha."
$env:CALL_API_URL = $Api
cargo run -q -p call-desktop

$itens = @(
    "Tab leva do usuário para a senha",
    "Shift+Tab volta para o campo anterior",
    "no cadastro, Tab passa pelos quatro campos na ordem da tela",
    "Enter fora dos campos entra, como o botão Entrar",
    "Enter dentro do campo Senha entra"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nIssue 01 (Tab no login) OK." -ForegroundColor Green
