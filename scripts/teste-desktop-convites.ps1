# Teste dos convites gerados no app desktop (convites 01): o botão Convidar, o diálogo de uso
# único ou com prazo, e quem vê o botão.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-convites.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-convites.ps1 -Api http://127.0.0.1:3001
#
# Você (no app) e quatro robôs: o rui, a lia e o caio usam os convites que você gera; a dona tem
# um servidor em que você entra como membro e vira moderador.
# Em cada passo, o script confere a API e pergunta o que você viu.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

# Token novo do robô `$Nome`: o access token dura 15 minutos, menos que este teste.
function Get-Token([string]$Nome) {
    (Invoke-Api POST "/auth/login" @{ login = (Get-LoginName $Nome); password = "senha-forte-1" }).Body.access_token
}

# Entra com o convite `$Codigo` como o robô `$Nome`; devolve o status.
function Join-Convite([string]$Nome, [string]$Codigo) {
    (Invoke-Api POST "/invites/$($Codigo.Trim())" $null (Get-Token $Nome)).Status
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
$versao = (Select-String -Path "$PSScriptRoot\..\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
if ($health.Body.version -ne $versao) {
    throw "O servidor em $Api é a v$($health.Body.version), e este teste é da v$versao. Pare o servidor e rode de novo: cargo run -p call-server"
}
Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
$env:CALL_API_URL = $Api
# O exe direto, noutra janela: um Ctrl+C no script não fecha o app junto.
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

$sufixo = Get-Random -Maximum 99999
foreach ($nome in "rui", "lia", "caio", "dona") { New-User "$nome$sufixo" | Out-Null }

Write-Host "1. No app, entre com a sua conta e crie um grupo ('Criar ou entrar num grupo', no fim da lista)." -ForegroundColor Cyan
Confirm-Step "há um + ao lado do nome do grupo que abre o convite, e 'Convidar' aparece no topo do canal de texto, no topo da sala e no menu do botão direito no nome do grupo"

Write-Host ""
Write-Host "2. Clique em 'Convidar'. Deixe 'Uso único' e clique em 'Gerar convite'. Depois, 'Copiar'." -ForegroundColor Cyan
Confirm-Step "o diálogo mostra o código, 'Uso único · vale até ...', e o 'Copiar' deu o aviso verde"
$codigo = Read-Host "Cole o código"
Test-Step "o rui entra com o convite de uso único (200)" ((Join-Convite "rui$sufixo" $codigo) -eq 200)
Test-Step "a lia é barrada: o convite acabou (404)" ((Join-Convite "lia$sufixo" $codigo) -eq 404)
Confirm-Step "o rui$sufixo apareceu na lista de membros"

Write-Host ""
Write-Host "3. No diálogo, escolha 'Com prazo', '1 hora' e '5 entradas'. Gere e copie." -ForegroundColor Cyan
Confirm-Step "'Vale por' e 'Entradas' só aparecem em 'Com prazo', e o código some ao mudar uma opção"
$codigo = Read-Host "Cole o código"
Test-Step "a lia entra (200)" ((Join-Convite "lia$sufixo" $codigo) -eq 200)
Test-Step "o caio entra (200)" ((Join-Convite "caio$sufixo" $codigo) -eq 200)
Test-Step "o rui, que já é membro, passa sem gastar entrada (200)" ((Join-Convite "rui$sufixo" $codigo) -eq 200)
Confirm-Step "o diálogo dizia '5 entradas · vale até ...' (uma hora à frente)"
Write-Host "   Feche o diálogo."

Write-Host ""
Write-Host "4. Agora você é membro comum num servidor da dona." -ForegroundColor Cyan
$dona = Get-Token "dona$sufixo"
$outro = (Invoke-Api POST "/guilds" @{ name = "Da dona $sufixo" } $dona).Body
$convite = (Invoke-Api POST "/guilds/$($outro.id)/invites" @{ expires_in = "1h"; max_uses = 1 } $dona).Body.code
Write-Host "   Entre pelo + com este convite (gerado pela dona):"
Write-Host "   $convite" -ForegroundColor Yellow
Read-Host "Enter quando estiver nele" | Out-Null
Confirm-Step "no grupo da dona, não há + ao lado do nome, e 'Convidar' não aparece no canal, na sala nem no menu do botão direito"
Read-Host "Enter para a dona te nomear moderador" | Out-Null
$dona = Get-Token "dona$sufixo"
$voce = @(@((Invoke-Api GET "/guilds/$($outro.id)/members" $null $dona).Body) | Where-Object { $_.user.id -ne $outro.owner_id })
$r = Invoke-Api PUT "/guilds/$($outro.id)/members/$($voce[0].user.id)/role" @{ role = "moderator" } $dona
Test-Step "a dona te nomeia moderador (200)" ($r.Status -eq 200) "(status $($r.Status))"
Confirm-Step "o botão 'Convidar' apareceu sozinho, e gerar um convite lá funciona"

Invoke-Api DELETE "/guilds/$($outro.id)" $null (Get-Token "dona$sufixo") | Out-Null

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nConvites gerados no app desktop (convites 01) OK." -ForegroundColor Green
