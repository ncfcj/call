# Teste do ícone ao lado do relógio, do X que esconde a janela e da instância única (spec
# bandeja-do-sistema). Usa a conta que já está aberta no Call deste computador.
#
# Uso:
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-bandeja.ps1

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

if (Get-Process call-desktop -ErrorAction SilentlyContinue) {
    throw "Feche o Call antes (também ao lado do relógio): com um aberto, o de teste não abre."
}
# Com o CALL_API_URL a instância única fica desligada.
Remove-Item Env:CALL_API_URL -ErrorAction SilentlyContinue

Write-Host "Compilando o app..."
cargo build -q -p call-desktop
if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }
$exe = Join-Path $PSScriptRoot "..\target\debug\call-desktop.exe"

function Confirm-Step([string]$Item) {
    Test-Step $Item ((Read-Host "Confere: $($Item)? (s/n)") -eq "s")
}

Start-Process $exe | Out-Null
Write-Host "Entre na sua conta, se ele pedir. Sem o ícone, ligue o Call em Configurações do Windows > Personalização > Barra de tarefas > Outros ícones da bandeja do sistema." -ForegroundColor Cyan
Confirm-Step "o ícone do Call está ao lado do relógio, nítido, e a dica do mouse mostra o seu @"

Read-Host "Minimize o Call e aperte Enter" | Out-Null
Start-Process $exe -Wait
Confirm-Step "a janela que já existia voltou para a frente"
Test-Step "há um Call só" (@(Get-Process call-desktop).Count -eq 1)

Read-Host "Maximize o Call, feche no X e aperte Enter" | Out-Null
Confirm-Step "a janela sumiu, o ícone ficou, e um aviso explicou isso (só na primeira vez)"
Start-Process $exe -Wait
Confirm-Step "a janela voltou para a frente, maximizada"

Write-Host "Feche no X de novo e peça para um amigo mandar uma mensagem privada e ligar." -ForegroundColor Cyan
Confirm-Step "não houve aviso desta vez, e a mensagem pôs o ponto vermelho no ícone"
Confirm-Step "a ligação trouxe a janela, e dá para atender"
Confirm-Step "com a janela de volta, o número de não lidas aparece na barra de tarefas"
Confirm-Step "na chamada, fechar no X não derruba a voz, e um clique no ícone traz a janela"
Confirm-Step "na chamada, 'Sair da conta' no menu do ícone pergunta antes; responda Não"

Write-Host "Desligue Configurações > Notificações > 'Continuar aberto ao lado do relógio' e feche no X." -ForegroundColor Cyan
Confirm-Step "o Call fechou e o ícone sumiu, sem sobrar um fantasma"
Start-Process $exe | Out-Null
Write-Host "Ligue o ajuste de novo e use 'Fechar o Call' no menu do ícone." -ForegroundColor Cyan
Confirm-Step "ele tinha aberto já na sua conta, e agora fechou"
Start-Sleep -Seconds 2
Test-Step "não sobrou nenhum Call aberto" (-not (Get-Process call-desktop -ErrorAction SilentlyContinue))

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s). Mande o $env:APPDATA\Call\log.txt." -ForegroundColor Red; exit 1 }
Write-Host "`nÍcone ao lado do relógio e instância única OK." -ForegroundColor Green
