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
    (Invoke-Api POST "/auth/login" @{ username = $Nome; password = "senha-forte-1" }).Body.access_token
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
Write-Host "2. Entre no canal de voz '$($canal.name)'." -ForegroundColor Cyan
Write-Host "   Engrenagem > Áudio > 'Seus sons de entrada e saída': em Entrada, 'Escolher arquivo'."
Write-Host "   Escolha um áudio de mais de 3 segundos."
Confirm-Step "apareceu o aviso vermelho dizendo que passa de 3 s"
Write-Host "   Agora escolha um de até 3 segundos, e o mesmo para a Saída (outro áudio)."
Confirm-Step "apareceu 'Som de entrada trocado' e 'Som de saída trocado', e os dois dizem 'personalizado'"
Confirm-Step "o 'Ouvir' de cada um toca o seu áudio, num volume parecido com o dos sons padrão"
$voce = @((Invoke-Api GET "/guilds/$($guild.id)/members" $null $ana).Body | Where-Object { $_.user.username -notlike "*$sufixo" })[0].user

Write-Host ""
Write-Host "3. A bia ouve o seu som: saia do canal e entre de novo." -ForegroundColor Cyan
Write-Host "   (A bia é robô: o script confere que o VOICE_STATE_UPDATE leva o seu som.)"
Send-Ws $wsBia @{ t = "SUBSCRIBE"; d = @{ guild_id = $guild.id } }
Receive-WsOf $wsBia "SUBSCRIBED" | Out-Null
Read-Host "Enter depois de entrar de novo" | Out-Null
$evento = $null
for ($i = 0; $i -lt 20 -and -not $evento; $i++) {
    $e = Receive-WsOf $wsBia "VOICE_STATE_UPDATE" 1000
    if ($e -and $e.d.user_id -eq $voce.id -and $e.d.channel_id) { $evento = $e }
}
Test-Step "a entrada vai para os outros com o seu som" ($evento -and $evento.d.join_sound -and $evento.d.leave_sound)
if ($evento) {
    $r = Invoke-Api GET "/user-sounds/$($evento.d.join_sound)" $null (Get-Token "bia$sufixo")
    Test-Step "a bia, num servidor em comum, baixa o seu som (200)" ($r.Status -eq 200)
}
Confirm-Step "você ouviu o seu som de entrada, não o padrão"
Read-Host "Enter para a ana entrar" | Out-Null
Set-Voz $wsAna $canal.id
Confirm-Step "a ana, sem som próprio, entrou com o som padrão (duas notas subindo)"
Read-Host "Enter para a ana sair" | Out-Null
Set-Voz $wsAna $null
Confirm-Step "e saiu com o padrão (descendo)"

Write-Host ""
Write-Host "4. Em Configurações > Áudio, clique em 'Usar o padrão' na Entrada." -ForegroundColor Cyan
Confirm-Step "a Entrada voltou a 'padrão', e o 'Ouvir' toca as duas notas subindo"
Write-Host "   Saia da chamada."
Confirm-Step "ao sair, tocou o seu som de saída"

Close-Ws $wsAna
Close-Ws $wsBia

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nSons de entrada e saída (sons de entrada 01) OK." -ForegroundColor Green
