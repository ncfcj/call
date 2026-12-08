# Teste da CPU de quem assiste a uma tela (tela-melhorias 03): a "Automática" pede a camada do
# tamanho do bloco, e os quadros são convertidos só até ele. Mede a CPU das duas janelas com o
# scripts\medir.ps1 assistindo no bloco e na tela cheia. Para comparar, rode também na versão
# anterior (git checkout v0.22.2) e anote os números.
#
# Duas janelas do app na mesma máquina, com duas contas: a Ana pelo endereço 127.0.0.1 e a Bia
# por localhost. O app guarda uma sessão por endereço da API, então as duas não se misturam.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-cpu-tela.ps1
#
# As duas janelas ficam na mesma voz: deixe as duas mudas para não dar microfonia.

param([int]$Porta = 3000, [int]$Segundos = 30)

$ErrorActionPreference = "Stop"
$Api = "http://127.0.0.1:$Porta"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }

$sufixo = Get-Random -Maximum 99999
$ana = "ana$sufixo"
$bia = "bia$sufixo"
$tokenAna = New-User $ana
$tokenBia = New-User $bia
$guild = (Invoke-Api POST "/guilds" @{ name = "CPU $sufixo" } $tokenAna).Body
$r = Invoke-Api POST "/invites/$(New-Invite $guild.id $tokenAna)" $null $tokenBia
Test-Step "a $bia entra no servidor da $ana" ($r.Status -eq 200) "(status $($r.Status))"

Write-Host "Compilando o app em release (a primeira vez demora)..."
cargo build -q --release -p call-desktop
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "release\call-desktop.exe"
$env:CALL_API_URL = "http://127.0.0.1:$Porta"
Start-Process $exe | Out-Null
$env:CALL_API_URL = "http://localhost:$Porta"
Start-Process $exe | Out-Null
Write-Host "Abriram duas janelas 'Call'. Se alguma abrir já logada com outra conta, clique na engrenagem, Conta, Sair da conta.`n"

Write-Host "1. Entre com $ana na primeira janela e com $bia na segunda (senha: senha-forte-1)." -ForegroundColor Cyan
Write-Host "   Nas duas, abra o servidor 'CPU $sufixo', entre no canal de voz 'Geral' e fique mudo."
Write-Host "   Na $ana, clique no monitor verde, deixe '4K 60fps' e escolha a Tela 1."
Write-Host "   Abra um vídeo em tela cheia na Tela 1, para a imagem mexer o tempo todo."
Write-Host "   Na $bia, clique no AO VIVO da $ana e deixe a janela da $bia no tamanho de sempre (não maximizada)."
Read-Host "Enter quando estiver assim" | Out-Null
Confirm-Step "na $bia, o botão da resolução mostra um valor menor que a tela da $ana (por exemplo, 540p para uma tela 1080p)"
Write-Host "   Medindo assistindo no bloco por $Segundos s. Não mexa no PC."
& "$PSScriptRoot\medir.ps1" -Alvo desktop -Cenario "assistindo no bloco" -Segundos $Segundos

Write-Host ""
Write-Host "2. Na tela cheia." -ForegroundColor Cyan
Write-Host "   Na $bia, clique em 'Tela cheia' e tire o mouse de cima."
Read-Host "Enter quando estiver assim" | Out-Null
Confirm-Step "na tela cheia a imagem está nítida (veio a camada maior)"
& "$PSScriptRoot\medir.ps1" -Alvo desktop -Cenario "assistindo em tela cheia" -Segundos $Segundos
Write-Host "   Saia da tela cheia (Esc)."

Write-Host ""
Write-Host "3. A escolha do menu continua valendo." -ForegroundColor Cyan
Write-Host "   Na $bia, no botão da resolução, escolha a maior (a do host)."
Confirm-Step "o botão passa a mostrar a resolução do host, mesmo no bloco, e a imagem continua sem piscar"
Write-Host "   Escolha 'Automática' de novo."
Confirm-Step "o botão volta ao valor menor do passo 1"

Write-Host ""
Write-Host "As linhas 'tela: automática pede a camada' do %APPDATA%\Call\log.txt dizem o que a $bia pediu."
Write-Host "Saiam da voz e fechem as duas janelas."
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
