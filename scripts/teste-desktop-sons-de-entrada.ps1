# Teste dos sons padrão de entrada e saída da sala de voz no app desktop (sons de entrada 01).
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-sons-de-entrada.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-sons-de-entrada.ps1 -Api http://127.0.0.1:3001
#
# Você (no app) e duas robôs, a ana e a bia, que entram e saem da voz pelo WebSocket. Use fone.
# Elas entram só no WebSocket, sem áudio: aparecem embaixo do canal de voz na barra de canais,
# mas não na faixa da chamada.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

# Põe o robô no canal `$Canal`, ou tira da voz com `$null`.
function Set-Voz($Ws, $Canal) {
    Send-Ws $Ws @{ t = "VOICE_STATE_UPDATE"; d = @{ channel_id = $Canal; muted = $false; deafened = $false; screen = $false } }
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
$versao = (Select-String -Path "$PSScriptRoot\..\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
if ($health.Body.version -ne $versao) {
    throw "O servidor em $Api é a v$($health.Body.version), e este teste é da v$versao. Pare o servidor e rode de novo: cargo run -p call-server"
}
Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
# Com o Call aberto, o exe fica travado e o build falha: sem isto, abriria o app antigo.
if ($LASTEXITCODE -ne 0) { throw "O build falhou. O Call está aberto? Feche-o e rode de novo." }
$env:CALL_API_URL = $Api
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

$sufixo = Get-Random -Maximum 99999
$ana = New-User "ana$sufixo"
$bia = New-User "bia$sufixo"

Write-Host "1. Entre com a sua conta, crie um servidor e clique em 'Convite'." -ForegroundColor Cyan
Write-Host "   Escolha 'Com prazo' (as duas robôs usam o mesmo convite) e gere."
$codigo = (Read-Host "Cole aqui (Ctrl+V) o código").Trim()
$guild = (Invoke-Api POST "/invites/$codigo" $null $ana).Body
Test-Step "a ana entra no servidor" ($null -ne $guild.id)
Test-Step "a bia entra no servidor" ((Invoke-Api POST "/invites/$codigo" $null $bia).Status -eq 200)
$canais = @((Invoke-Api GET "/guilds/$($guild.id)/channels" $null $ana).Body | Where-Object { $_.kind -eq "voice" })
$canal = $canais[0]
$wsAna = Connect-Ws $ana; Start-KeepAlive $wsAna
$wsBia = Connect-Ws $bia; Start-KeepAlive $wsBia

Write-Host ""
Write-Host "2. Entre no canal de voz '$($canal.name)'." -ForegroundColor Cyan
Confirm-Step "ao conectar, tocou um som curto de duas notas, subindo"
Read-Host "Enter para a ana entrar" | Out-Null
Set-Voz $wsAna $canal.id
Confirm-Step "tocou o mesmo som de entrada, e a ana apareceu embaixo do canal na barra de canais"
Read-Host "Enter para a ana sair" | Out-Null
Set-Voz $wsAna $null
Confirm-Step "tocou um som diferente, descendo"

Write-Host ""
Write-Host "3. A bia vai entrar e sair cinco vezes seguidas." -ForegroundColor Cyan
Read-Host "Enter para começar" | Out-Null
foreach ($i in 1..5) { Set-Voz $wsBia $canal.id; Start-Sleep -Milliseconds 400; Set-Voz $wsBia $null; Start-Sleep -Milliseconds 400 }
Confirm-Step "tocou um som só, não dez"

Write-Host ""
Write-Host "4. Abra a engrenagem > Áudio, em 'Sons de entrada e saída'." -ForegroundColor Cyan
Write-Host "   Baixe o volume para uns 20% e clique em 'Ouvir'."
Confirm-Step "o som de entrada tocou mais baixo"
Write-Host "   Desmarque 'Tocar quando alguém entra ou sai da sua sala de voz'."
Read-Host "Enter para a ana entrar" | Out-Null
Set-Voz $wsAna $canal.id
Confirm-Step "não tocou nada"
Write-Host "   Marque de novo, feche as Configurações e clique no botão de som (headset) para ficar sem som."
Read-Host "Enter para a ana sair" | Out-Null
Set-Voz $wsAna $null
Confirm-Step "sem som, não tocou nada"
Write-Host "   Volte o som e saia da chamada."
Confirm-Step "ao sair, tocou o som de saída"

Close-Ws $wsAna
Close-Ws $wsBia

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nSons de entrada e saída (sons de entrada 01) OK." -ForegroundColor Green
