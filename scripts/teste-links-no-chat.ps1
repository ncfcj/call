# Teste da spec links-no-chat: abrir e copiar os links das mensagens no app desktop.
#
# Uso (com a API rodando; por padrão a local):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-links-no-chat.ps1
#
# Precisa de um canal de texto, de um canal de voz e de uma conversa privada.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
Write-Host ""
Write-Host "O app vai abrir. Faça os passos abaixo e feche a janela para responder." -ForegroundColor Cyan
Write-Host "  1. Num canal, mande: veja https://example.com/a. e www.example.com (fim). Os dois ficam sublinhados, sem o ponto e sem o parêntese."
Write-Host "  2. Com o mouse em cima de um link, o cursor vira a mãozinha. Clique: o navegador padrão abre, e o Call continua aberto."
Write-Host "  3. Botão direito no link: Abrir link e Copiar link. Copie e cole no Bloco de Notas."
Write-Host "  4. Mande: google.com twitch.tv/teste. Os dois são links. Depois mande: ok.de boa, eu@gmail.com javascript:alert(1) file:///C:/Windows. Nada fica sublinhado nem abre."
Write-Host "  5. Mande: http://2130706433. O clique não abre: o menu mostra antes o site de verdade, 127.0.0.1."
Write-Host "  6. Arraste o mouse por cima de uma mensagem com link e aperte Ctrl+C: o trecho é copiado, e o navegador não abre."
Write-Host "  7. Repita o clique num link no chat de uma sala e numa conversa privada."
$env:CALL_API_URL = $Api
cargo run -q -p call-desktop

$itens = @(
    "os links aparecem sublinhados, sem a pontuação da frase",
    "google.com, sem https://, também é link",
    "o clique abre o navegador padrão",
    "o botão direito abre e copia o link",
    "javascript: e file: são texto comum",
    "o link que engana mostra o site antes de abrir",
    "selecionar e copiar por cima de um link ainda funciona",
    "funciona na sala e na conversa privada"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nLinks no chat OK." -ForegroundColor Green
