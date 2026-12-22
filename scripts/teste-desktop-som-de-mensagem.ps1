# Teste do som de mensagem nova no app desktop (som-de-mensagem 01).
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-som-de-mensagem.ps1
#
# Você (no app) e um robô, o teo, que manda mensagens no seu servidor e na conversa privada.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

# Espera a pessoa trocar de janela, manda `$Vezes` mensagens e confere que o servidor as aceitou.
function Send-Depois([string]$Canal, [string]$Texto, [int]$Vezes = 1) {
    Write-Host "   A mensagem sai em 6 s..."
    Start-Sleep -Seconds 6
    foreach ($i in 1..$Vezes) {
        $r = Invoke-Api POST "/channels/$Canal/messages" @{ content = "$Texto $i" } $teo
        if ($r.Status -ne 201) { Test-Step "o teo manda a mensagem" $false "(status $($r.Status))" }
    }
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
# Com o Call aberto, o exe fica travado e o build falha: sem isto, abriria o app antigo.
if ($LASTEXITCODE -ne 0) { throw "O build falhou. O Call está aberto? Feche-o e rode de novo." }
$env:CALL_API_URL = $Api
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

$teo = New-User "teo$(Get-Random -Maximum 99999)"

Write-Host "1. Entre com a sua conta, crie um servidor, clique em 'Convite' e gere um 'Com prazo'." -ForegroundColor Cyan
$codigo = (Read-Host "Cole aqui (Ctrl+V) o código").Trim()
$guild = (Invoke-Api POST "/invites/$codigo" $null $teo).Body
Test-Step "o teo entra no servidor" ($null -ne $guild.id)
$canal = @((Invoke-Api GET "/guilds/$($guild.id)/channels" $null $teo).Body | Where-Object { $_.kind -eq "text" })[0]
$eu = (Read-Host "Qual é o seu nome público (o @)").Trim().TrimStart("@").ToLower()
Test-Step "o teo pede amizade" ((Invoke-Api POST "/friends/requests" @{ username = $eu } $teo).Status -eq 201)
Read-Host "Aceite o pedido em Amigos e dê Enter" | Out-Null
$amigo = @((Invoke-Api GET "/friends" $null $teo).Body | Where-Object { $_.relation -eq "friend" })[0]
Test-Step "vocês são amigos" ($null -ne $amigo)
$dm = (Invoke-Api POST "/dms" @{ user_id = $amigo.user.id } $teo).Body.channel_id

Write-Host "`n2. Engrenagem > Notificações > 'Som de mensagem nova': clique em 'Ouvir'." -ForegroundColor Cyan
Confirm-Step "tocou uma nota curta, e as duas opções estão marcadas"

Write-Host "`n3. Dê Enter e deixe o Call minimizado." -ForegroundColor Cyan
Read-Host | Out-Null
Send-Depois $dm "privada"
Confirm-Step "tocou na mensagem privada"
Send-Depois $canal.id "canal" 3
Confirm-Step "tocou uma vez só, com três mensagens seguidas no canal"

Write-Host "`n4. Dê Enter, volte ao Call e abra o canal '$($canal.name)', com a janela em foco." -ForegroundColor Cyan
Read-Host | Out-Null
Send-Depois $canal.id "lendo"
Confirm-Step "a mensagem apareceu na tela sem som"

Write-Host "`n5. Desmarque 'Tocar nos canais de texto em servidores', dê Enter e minimize o Call." -ForegroundColor Cyan
Read-Host | Out-Null
Send-Depois $canal.id "calado"
Confirm-Step "o canal não tocou"
Send-Depois $dm "ainda toca"
Confirm-Step "a mensagem privada tocou"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nSom de mensagem nova (som-de-mensagem 01) OK." -ForegroundColor Green
