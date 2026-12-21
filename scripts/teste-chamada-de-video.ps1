# Teste da chamada de vídeo no app desktop (chamada-de-video 01 e 02): ligar a câmera num canal de
# voz e na chamada privada, ver a câmera da outra pessoa no bloco dela, a sua espelhada, ampliar e
# voltar, o ícone na lista de canais e a câmera tirada no meio.
#
# Duas janelas do app na mesma máquina, com duas contas: a Ana pelo endereço 127.0.0.1 e a Bia
# por localhost. Só uma janela liga a câmera (o Windows não deixa dois apps abrirem a mesma
# câmera ao mesmo tempo); a outra só assiste. Para testar as duas câmeras, use dois PCs.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-chamada-de-video.ps1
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
$guild = (Invoke-Api POST "/guilds" @{ name = "Vídeo $sufixo" } $tokenAna).Body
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
Write-Host "   Nas duas, abra o servidor 'Vídeo $sufixo' e entre no canal de voz 'Geral'."
Read-Host "Enter quando as duas estiverem na voz" | Out-Null
Confirm-Step "ao lado do monitor verde há um botão de câmera cinza, nas duas janelas"

Write-Host ""
Write-Host "2. Ligar a câmera." -ForegroundColor Cyan
Write-Host "   Na $ana, clique no botão de câmera."
Confirm-Step "a luz da câmera acendeu e o botão da $ana ficou verde"
Confirm-Step "no bloco da $ana, na janela dela, aparece a câmera espelhada (levante a mão direita: ela aparece do lado direito)"
Confirm-Step "na $bia, o bloco da $ana mostra a câmera sem espelhar (a mão direita aparece do lado esquerdo)"
Confirm-Step "na lista de canais das duas janelas, a $ana tem um ícone de câmera ao lado do nome"

Write-Host ""
Write-Host "3. Ampliar." -ForegroundColor Cyan
Write-Host "   Na $bia, clique no bloco da $ana."
Confirm-Step "a câmera da $ana ocupa a área grande, com 'Câmera de $ana' em cima e um X"
Write-Host "   Clique no X."
Confirm-Step "voltaram os blocos"
Write-Host "   Clique no bloco de novo e depois na própria câmera ampliada."
Confirm-Step "clicar na câmera ampliada também volta aos blocos"

Write-Host ""
Write-Host "4. Tela e câmera dividem a área grande." -ForegroundColor Cyan
Write-Host "   Na $ana, compartilhe a Tela 1. Na $bia, amplie a câmera da $ana e depois clique em AO VIVO."
Confirm-Step "a tela substituiu a câmera ampliada (uma coisa por vez)"
Write-Host "   Na $bia, pare de assistir. Na $ana, pare de transmitir."
Confirm-Step "o bloco da $ana voltou a mostrar a câmera, nas duas janelas"

Write-Host ""
Write-Host "5. Desligar e sair." -ForegroundColor Cyan
Write-Host "   Na $ana, clique no botão de câmera verde."
Confirm-Step "a luz apagou, o bloco da $ana voltou à bolinha nas duas janelas e o ícone sumiu da lista"
Write-Host "   Ligue de novo e saia da voz pela $ana."
Confirm-Step "a luz apagou ao sair"

Write-Host ""
Write-Host "6. Chamada privada." -ForegroundColor Cyan
Write-Host "   A $bia aceita a amizade da $ana (Amigos). A $ana liga para a $bia, e a $bia atende."
Write-Host "   Na $ana, ligue a câmera."
Confirm-Step "a $bia vê a câmera da $ana no bloco dela, na chamada privada"
Write-Host "   Desliguem a chamada."
Confirm-Step "a luz apagou"

Write-Host ""
Write-Host "7. Câmera tirada no meio (só com câmera USB; senão, pule com 's')." -ForegroundColor Cyan
Write-Host "   A $ana entra na voz, liga a câmera e tira o cabo dela."
Confirm-Step "o botão voltou a cinza, a câmera sumiu do bloco na $bia e o app não travou"
Write-Host "   Saiam da voz e fechem as duas janelas."

Write-Host ""
Write-Host "Se algo falhou, mande as linhas 'câmera:' e 'voz:' do %APPDATA%\Call\log.txt."
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
