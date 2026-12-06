# Teste só do volume da transmissão (compartilhamento-de-tela 01): o botão direito em cima da
# tela assistida, ou na pessoa embaixo do canal de voz, tem "VOLUME DA TRANSMISSÃO", separado do
# da voz, com a transmissão com ou sem som.
#
# Duas janelas do app na mesma máquina, com duas contas: a Ana pelo endereço 127.0.0.1 e a Bia
# por localhost.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-volume-da-transmissao.ps1
#
# As duas janelas ficam na mesma voz: deixe o som do computador baixo para não dar microfonia.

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

Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
$env:CALL_API_URL = "http://127.0.0.1:$Porta"
Start-Process $exe | Out-Null
$env:CALL_API_URL = "http://localhost:$Porta"
Start-Process $exe | Out-Null
Write-Host "Abriram duas janelas 'Call'. Se alguma abrir já logada com outra conta, clique na engrenagem, Conta, Sair da conta.`n"

Write-Host "1. Entre com $ana na primeira janela e com $bia na segunda (senha: senha-forte-1)." -ForegroundColor Cyan
Write-Host "   Nas duas, abra o servidor 'Tela $sufixo' e clique no canal de voz 'Geral'."
Write-Host "   Abra um vídeo com som no navegador e deixe tocando."
Write-Host "   Na $ana, clique no monitor verde, aba 'Janelas', marque 'Compartilhar também o som da janela' e escolha o navegador."
Write-Host "   Na $bia, clique no AO VIVO da $ana para assistir."
Read-Host "Enter quando a $bia estiver vendo e ouvindo o vídeo" | Out-Null

Write-Host ""
Write-Host "2. Pelo botão direito na transmissão." -ForegroundColor Cyan
Write-Host "   Na $bia, clique com o botão direito em cima da tela da $ana."
Confirm-Step "o menu tem 'VOLUME DO USUÁRIO' e, embaixo, 'VOLUME DA TRANSMISSÃO'"
Write-Host "   Arraste o da transmissão até 0% e fale algo na $ana."
Confirm-Step "o som do vídeo sumiu na $bia e a voz da $ana continua"
Write-Host "   Feche o menu e abra de novo do mesmo jeito."
Confirm-Step "a transmissão continua em 0%"
Write-Host "   Volte a transmissão para 100%."
Confirm-Step "o som do vídeo voltou"

Write-Host ""
Write-Host "3. Pela pessoa embaixo do canal e na tela cheia." -ForegroundColor Cyan
Write-Host "   Na $bia, clique com o botão direito na $ana embaixo do canal 'Geral', na coluna da esquerda."
Confirm-Step "o mesmo menu, com os dois volumes"
Write-Host "   Feche o menu. Na $bia, clique em 'Tela cheia' e depois com o botão direito em cima da tela."
Confirm-Step "o menu com os dois volumes abre por cima da tela cheia"
Write-Host "   Aperte Esc para sair da tela cheia."

Write-Host ""
Write-Host "4. Uma tela inteira, sem som." -ForegroundColor Cyan
Write-Host "   Na $ana, monitor vermelho, 'Mudar o que transmite', aba 'Telas', Tela 1."
Write-Host "   Na $bia, clique com o botão direito em cima da tela da $ana."
Confirm-Step "o menu também tem 'VOLUME DA TRANSMISSÃO'"
Write-Host "   Saiam da voz e fechem as duas janelas."

Write-Host ""
Write-Host "Se algo falhou, mande as linhas 'tela:' e 'voz:' do %APPDATA%\Call\log.txt."
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
