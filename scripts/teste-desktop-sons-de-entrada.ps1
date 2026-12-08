# Teste dos sons de entrada e saída de cada pessoa no app desktop (sons de entrada 01).
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-sons-de-entrada.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-sons-de-entrada.ps1 -Api http://127.0.0.1:3001
#
# Você (no app) e duas robôs, a ana e a bia, que entram e saem da voz pelo WebSocket. Use fone.
# Elas entram só no WebSocket, sem áudio: o som toca, mas elas não aparecem na lista da chamada,
# que mostra só quem está com o áudio conectado.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

# Põe o robô no canal `$Canal`, ou tira da voz com `$null`.
function Get-Token([string]$Nome) {
    (Invoke-Api POST "/auth/login" @{ login = (Get-LoginName $Nome); password = "senha-forte-1" }).Body.access_token
}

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
Write-Host "2. Na barra de canais, clique no balão ao lado do canal de voz '$($canal.name)'." -ForegroundColor Cyan
Confirm-Step "abriu o chat do canal de voz, com o botão 'Entrar na chamada', sem entrar nela"
Write-Host "   Engrenagem > Áudio > 'Seus sons de entrada e saída': escolha um áudio de até 3 s na Entrada."
Confirm-Step "a linha diz 'Entrada:' com o nome do arquivo, como o toque da chamada"
Write-Host "   Clique em 'Usar o padrão' na Entrada."
Confirm-Step "a linha voltou a 'Entrada: Padrão'"

Write-Host ""
Write-Host "3. Entre no canal de voz '$($canal.name)'." -ForegroundColor Cyan
Read-Host "Enter para a ana entrar" | Out-Null
Set-Voz $wsAna $canal.id
# Um som por pessoa a cada 5 s: antes disso, a saída dela seria ignorada.
Write-Host "   Esperando 6 s..."
Start-Sleep -Seconds 6
Set-Voz $wsAna $null
Confirm-Step "a ana saiu com o som padrão de saída (duas notas descendo)"

Close-Ws $wsAna
Close-Ws $wsBia

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nSons de entrada e saída (sons de entrada 01) OK." -ForegroundColor Green
