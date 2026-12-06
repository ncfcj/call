# Teste do compartilhamento de tela no app desktop (compartilhamento-de-tela 01), 2ª rodada: só
# o que mudou depois da primeira. A página da chamada no servidor com o chat do canal de voz, o
# diálogo com abas e miniaturas, a prévia da própria tela, as cores dos botões, sem borda amarela,
# assistir pelo menu do botão direito (entrando no canal), sem piscar, parar de assistir e tela
# cheia nos controles, o som de uma janela e a janela fechada parando o compartilhamento.
#
# Duas janelas do app na mesma máquina, com duas contas: a Ana pelo endereço 127.0.0.1 e a Bia
# por localhost. O app guarda uma sessão por endereço da API, então as duas não se misturam.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-compartilhamento-de-tela.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-compartilhamento-de-tela.ps1 -Porta 3001
#
# As duas janelas ficam na mesma voz: deixe o som do computador baixo (ou as duas mudas) para não
# dar microfonia.

param([int]$Porta = 3000)

$ErrorActionPreference = "Stop"
$Api = "http://127.0.0.1:$Porta"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
$versao = (Select-String -Path "$PSScriptRoot\..\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
if ($health.Body.version -ne $versao) {
    throw "O servidor em $Api é a v$($health.Body.version), e este teste é da v$versao. Pare o servidor e rode de novo: cargo run -p call-server"
}

$sufixo = Get-Random -Maximum 99999
$ana = "ana$sufixo"
$bia = "bia$sufixo"
$tokenAna = New-User $ana
$tokenBia = New-User $bia
$guild = (Invoke-Api POST "/guilds" @{ name = "Tela $sufixo" } $tokenAna).Body
$r = Invoke-Api POST "/invites/$(New-Invite $guild.id $tokenAna)" $null $tokenBia
Test-Step "a $bia entra no servidor da $ana" ($r.Status -eq 200) "(status $($r.Status))"
$r = Invoke-Api POST "/friends/requests" @{ username = $bia } $tokenAna
Test-Step "a $ana pede amizade à $bia" ($r.Status -eq 201) "(status $($r.Status))"

Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
$env:CALL_API_URL = "http://127.0.0.1:$Porta"
Start-Process $exe | Out-Null
$env:CALL_API_URL = "http://localhost:$Porta"
Start-Process $exe | Out-Null
Write-Host "Abriram duas janelas 'Call'. Se alguma abrir já logada com outra conta, clique na engrenagem, Conta, Sair da conta.`n"

Write-Host "1. Entre com $ana na primeira janela e com $bia na segunda (senha: senha-forte-1)." -ForegroundColor Cyan
Write-Host "   Na $bia, aceite o pedido de amizade da $ana em Amigos. Nas duas, abra o servidor 'Tela $sufixo'."
Write-Host "   Na $ana, clique no canal de voz 'Geral'. A $bia fica fora da voz e no canal de texto."
Read-Host "Enter quando estiver assim" | Out-Null
Confirm-Step "na $ana, o meio virou a página da chamada: em cima, a faixa com o seu bloco e os controles; embaixo, o chat do canal 'Geral'; a lista de membros continua à direita"
Confirm-Step "nos controles da faixa (mudo, som, monitor, telefone) e no painel de voz, o monitor tem fundo verde"

Write-Host ""
Write-Host "2. O diálogo." -ForegroundColor Cyan
Write-Host "   Na $ana, clique no monitor verde."
Confirm-Step "o diálogo tem as abas 'Telas' e 'Janelas'; em Telas aparece a miniatura de cada tela"
Write-Host "   Clique na aba 'Janelas'."
Confirm-Step "aparecem as janelas abertas com a miniatura de cada uma e, embaixo, a opção 'Compartilhar também o som da janela'"
Write-Host "   Volte para 'Telas' e clique na Tela 1."
Confirm-Step "o monitor ficou vermelho ('Parar de compartilhar'), não há borda amarela em volta da tela, e o seu bloco mostra a prévia da sua tela, com o 'AO VIVO'"

Write-Host ""
Write-Host "3. Assistir pelo menu, de fora da voz." -ForegroundColor Cyan
Write-Host "   Na $bia (fora da voz), clique com o botão direito na $ana, na lista de membros à direita."
Confirm-Step "o menu tem 'Assistir à transmissão' com o ícone do monitor"
Write-Host "   Clique nele."
Confirm-Step "a $bia entrou no canal de voz, abriu a página da chamada e, em poucos segundos, a faixa mostra a tela da $ana"
Write-Host "   Mexa uma janela na tela por uns 10 segundos olhando a $bia."
Confirm-Step "a tela na $bia não pisca"
Confirm-Step "nos controles da $bia, entre o monitor e o telefone, há 'Parar de assistir' e 'Tela cheia', sem botão de parar em cima da tela"
Write-Host "   Na $bia, clique em 'Tela cheia'."
Confirm-Step "a tela da $ana ocupa o monitor inteiro, com 'Sair da tela cheia' no canto"
Write-Host "   Aperte Esc."
Confirm-Step "voltou à janela normal, ainda assistindo"
Write-Host "   Na $bia, clique em 'Parar de assistir'."
Confirm-Step "voltaram os dois blocos (o da $ana com a prévia e o 'AO VIVO')"
Write-Host "   Na $bia, clique com o botão direito no bloco da $ana e em 'Assistir à transmissão'."
Confirm-Step "a tela voltou"

Write-Host ""
Write-Host "4. O chat do canal de voz." -ForegroundColor Cyan
Write-Host "   Na $bia, escreva 'oi da voz' na caixa embaixo da faixa e aperte Enter."
Confirm-Step "a mensagem aparece nas duas, no chat do canal 'Geral', e o canal de texto 'geral' não a tem"

Write-Host ""
Write-Host "5. Uma janela com som, e ela fechar." -ForegroundColor Cyan
Write-Host "   Abra um vídeo com som no navegador. Na $ana, clique no monitor vermelho para parar."
Write-Host "   Clique de novo no monitor, aba 'Janelas', marque 'Compartilhar também o som da janela' e escolha o navegador. Na $bia, assista."
Confirm-Step "na $bia aparece só o navegador e se ouve o som do vídeo (a $ana não ouve o vídeo em dobro)"
Write-Host "   Na $ana, pare. Abra o Bloco de Notas, compartilhe a janela dele, e a $bia assiste."
Write-Host "   Feche o Bloco de Notas (sem salvar)."
Confirm-Step "em uns 2 segundos, na $ana o compartilhamento parou sozinho (monitor verde de novo), e na $bia a tela sumiu"
Write-Host "   As duas saem da voz."

Write-Host ""
Write-Host "6. Na chamada privada." -ForegroundColor Cyan
Write-Host "   Na $ana, abra Amigos, a conversa com a $bia, e ligue. Atenda na $bia. A $ana compartilha a Tela 1 e a $bia assiste."
Confirm-Step "os controles são os mesmos do servidor: monitor vermelho na $ana com a prévia no bloco dela; na $bia, 'Parar de assistir' e 'Tela cheia' antes do telefone"
Write-Host "   Desliguem e fechem as duas janelas."

Write-Host ""
Write-Host "Se algo falhou, mande as linhas 'tela:' e 'voz:' do %APPDATA%\Call\log.txt."
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
