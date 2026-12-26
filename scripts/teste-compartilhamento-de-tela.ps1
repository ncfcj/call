# Teste do compartilhamento de tela no app desktop (compartilhamento-de-tela 01), 3ª rodada: só
# o que mudou depois da segunda. Assistir pelo menu entrando no canal (falhou na 2ª), a qualidade
# no diálogo, o menu de opções da transmissão (qualidade, trocar o que transmite, parar), os
# controles da tela cheia que somem sozinhos e o volume do som da transmissão.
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
Write-Host "   Nas duas, abra o servidor 'Tela $sufixo'. Na $ana, clique no canal de voz 'Geral'. A $bia fica fora da voz."
Read-Host "Enter quando estiver assim" | Out-Null
Write-Host "   Na $ana, clique no monitor verde."
Confirm-Step "embaixo do diálogo há 'Qualidade' com '4K 60fps' escolhido, e a lista vai até '480p 30fps'"
Write-Host "   Deixe em 4K 60fps e clique na Tela 1."

Write-Host ""
Write-Host "2. Assistir pelo menu, de fora da voz (o que falhou na rodada anterior)." -ForegroundColor Cyan
Write-Host "   Na $bia, clique com o botão direito na $ana, na lista de membros à direita, e em 'Assistir à transmissão'."
Confirm-Step "a $bia entrou na voz e, em poucos segundos, aparece a tela da $ana, sem precisar parar e assistir de novo"

Write-Host ""
Write-Host "3. O menu da transmissão." -ForegroundColor Cyan
Write-Host "   Na $ana, clique no monitor vermelho."
Confirm-Step "abre um menu com 'Sua transmissão', a qualidade de agora (4K 60fps), 'Qualidade da transmissão', 'Mudar o que transmite' e 'Parar de transmitir' (vermelho)"
Write-Host "   Clique em 'Qualidade da transmissão' e escolha '720p 30fps'."
Confirm-Step "na $bia, a tela continua sozinha (pode piscar uma vez) e fica visivelmente menos nítida"
Write-Host "   Abra um vídeo com som no navegador. Na $ana, monitor vermelho, 'Mudar o que transmite'."
Confirm-Step "o diálogo abre com a qualidade em '720p 30fps'"
Write-Host "   Aba 'Janelas', marque 'Compartilhar também o som da janela' e escolha o navegador."
Confirm-Step "na $bia, a tela virou o navegador sozinha, com o som do vídeo, sem parar de assistir"

Write-Host ""
Write-Host "4. O volume da transmissão." -ForegroundColor Cyan
Write-Host "   Na $bia, clique com o botão direito na $ana embaixo do canal 'Geral', na coluna da esquerda."
Confirm-Step "o menu tem 'Volume do usuário' e, embaixo, 'Volume da transmissão'"
Write-Host "   Arraste o da transmissão até 0%."
Confirm-Step "o som do vídeo sumiu na $bia e a voz da $ana continua (fale algo na $ana)"
Write-Host "   Volte a transmissão para 100% e feche o menu."

Write-Host ""
Write-Host "4b. A tela inteira com som." -ForegroundColor Cyan
Write-Host "   As duas janelas são programas diferentes para o Windows: aqui, o que a $bia toca entra no som da tela."
Write-Host "   Deixe as duas mudas. Na $ana, monitor vermelho, 'Mudar o que transmite', aba 'Telas'."
Confirm-Step "a caixa agora diz 'Compartilhar também o som do computador'"
Write-Host "   Marque a caixa, escolha a Tela 1 e toque um vídeo no navegador."
Confirm-Step "na $bia, chegam a tela inteira e o som do vídeo"
Write-Host "   Fora deste teste, com dois PCs e fone: quem assiste fala e confere que não ouve a própria voz de volta."

Write-Host ""
Write-Host "5. A tela cheia." -ForegroundColor Cyan
Write-Host "   Na $bia, clique em 'Tela cheia' e não mexa o mouse."
Confirm-Step "os controles (mudo, som, monitor, parar de assistir, sair da tela cheia, telefone) aparecem embaixo e somem em uns 3 segundos"
Write-Host "   Leve o mouse até a parte de baixo da tela."
Confirm-Step "os controles voltam e ficam enquanto o mouse está ali; saindo, somem de novo em uns 3 segundos"
Write-Host "   Pelos controles, clique em 'Sair da tela cheia'."
Confirm-Step "voltou à janela normal, ainda assistindo"

Write-Host ""
Write-Host "6. Parar pelo menu." -ForegroundColor Cyan
Write-Host "   Na $ana, monitor vermelho, 'Parar de transmitir'."
Confirm-Step "o monitor da $ana voltou a verde e a tela sumiu na $bia"
Write-Host "   Saiam da voz e fechem as duas janelas."

Write-Host ""
Write-Host "Se algo falhou, mande as linhas 'tela:' e 'voz:' do %APPDATA%\Call\log.txt."
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
