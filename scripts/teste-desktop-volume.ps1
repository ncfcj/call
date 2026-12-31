# Teste da issue 03 (desktop-ajustes): volume de cada pessoa na chamada, de 0% a 200%.
#
# Uso (com a API rodando; por padrão a local):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-volume.ps1
#
# Precisa de mais duas pessoas no mesmo canal de voz (no app do PC ou do celular), falando, para
# comparar uma com a outra. Use fone de ouvido.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Compilando o app (a primeira vez demora; o SDK com patch recompila o C++)..."
cargo build -q -p call-desktop
Write-Host ""
Write-Host "O app vai abrir. Faça os passos abaixo e feche a janela para responder." -ForegroundColor Cyan
Write-Host "  1. Entre no canal de voz com as outras duas pessoas (A e B) e peça para elas falarem."
Write-Host "  2. Clique com o botão direito no nome de A na lista da chamada: abre um menu no cursor com o volume e, embaixo, as mesmas opções da lista de membros (as que o seu cargo e a amizade permitem). Clique fora: fecha."
Write-Host "  3. Ponha A em 0%: você para de ouvir A e continua ouvindo B."
Write-Host "  4. Ponha A em 200%: A fica mais alta que B. Volte A para 100%: fica como B."
Write-Host "  5. Deixe A em 50%. Ligue e desligue o 'Som' (deaf): A volta em 50%, não em 100%."
Write-Host "  6. Pergunte a A e B: elas continuam ouvindo você e uma à outra como antes."
Write-Host "  7. Saia e entre de novo no canal; depois feche e abra o app: A continua em 50%."
$env:CALL_API_URL = $Api
cargo run -q -p call-desktop

$itens = @(
    "o botão direito no nome de outra pessoa abre o menu com o volume e as opções da lista de membros, e clicar fora fecha",
    "em 0%, só aquela pessoa fica sem som",
    "em 200% ela fica mais alta, e em 100% volta ao normal",
    "depois do deaf, o volume escolhido continua",
    "os outros continuam se ouvindo e ouvindo você como antes",
    "o volume continua depois de sair e entrar, e de fechar e abrir o app"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nIssue 03 (volume por pessoa) OK." -ForegroundColor Green
