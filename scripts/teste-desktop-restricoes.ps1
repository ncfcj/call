# Teste da issue 06 de governanca no app desktop: o diálogo de restrições do canal e a caixa de
# mensagem desligada para quem não pode escrever.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-restricoes.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-restricoes.ps1 -Api http://127.0.0.1:3001
#
# Parte 1: você é o dono e restringe, pelo diálogo, o cargo de membro e depois só o rui; a lia
# (outro robô) mostra que a restrição da pessoa não pega nos outros membros.
# Parte 2: você é membro, e a dona (um robô) restringe o cargo de membro e depois você; a caixa de
# mensagem desliga e religa na hora, só no canal restrito.
# Em cada passo, o script confere a API e pergunta o que você viu.

param([string]$Api = "http://127.0.0.1:3000")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

function Write-Msg($Token, $Canal) {
    return (Invoke-Api POST "/channels/$Canal/messages" @{ content = "oi" } $Token).Status
}

function Set-Restricoes($Token, $Canal, $Lista) {
    # Um array de um item só vira objeto no ConvertTo-Json do PowerShell 5.1: o -InputObject evita.
    $req = [System.Net.HttpWebRequest]::Create("$Api/channels/$Canal/restrictions")
    $req.Method = "PUT"
    $req.Headers.Add("Authorization", "Bearer $Token")
    $req.ContentType = "application/json; charset=utf-8"
    $bytes = [System.Text.Encoding]::UTF8.GetBytes((ConvertTo-Json -InputObject @($Lista) -Compress -Depth 5))
    $stream = $req.GetRequestStream()
    $stream.Write($bytes, 0, $bytes.Length)
    $stream.Close()
    try { $res = $req.GetResponse() } catch [System.Net.WebException] { $res = $_.Exception.Response }
    $status = [int]$res.StatusCode
    $res.Close()
    return $status
}

function Get-Geral($Token, $Guild) {
    return (@(@((Invoke-Api GET "/guilds/$Guild/channels" $null $Token).Body) | Where-Object { $_.kind -eq "text" }))[0].id
}

$health = Invoke-Api GET "/health"
if ($health.Status -ne 200) { throw "API fora do ar em $Api" }
Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
$env:CALL_API_URL = $Api
# O exe direto, noutra janela: um Ctrl+C no script não fecha o app junto.
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

$sufixo = Get-Random -Maximum 99999
$rui = New-User "rui$sufixo"
$lia = New-User "lia$sufixo"

Write-Host "Parte 1: você é o dono" -ForegroundColor Cyan
Write-Host "1. No app, entre com a sua conta e crie um servidor (o + na barra)."
Write-Host "   Depois, clique em 'Convite', escolha 'Com prazo' e 'Sem limite', gere e copie o código."
$codigo = Read-Host "Cole o código do convite"
$guild = (Invoke-Api POST "/invites/$($codigo.Trim())" $null $rui).Body
Invoke-Api POST "/invites/$($codigo.Trim())" $null $lia | Out-Null
$g = $guild.id
$geral = Get-Geral $rui $g
Test-Step "o rui e a lia entraram em '$($guild.name)'" ((Write-Msg $lia $geral) -eq 201)
Write-Host "   Clique no ícone do servidor na barra da esquerda para recarregar a lista de membros."

Write-Host ""
Write-Host "2. Botão direito no # geral > 'Restrições'. Na tabela CARGO, marque 'Não escreve' em 'Membros' e salve." -ForegroundColor Cyan
Read-Host "Enter depois de salvar" | Out-Null
Test-Step "o rui não escreve no # geral (403)" ((Write-Msg $rui $geral) -eq 403)
Test-Step "a lia também não (403)" ((Write-Msg $lia $geral) -eq 403)
Confirm-Step "o diálogo mostrou duas tabelas: CARGO (membros e moderadores) e PESSOA (rui$sufixo e lia$sufixo, sem você)"

Write-Host ""
Write-Host "3. Abra as Restrições de novo: desmarque 'Membros' na tabela CARGO, marque 'Não escreve' no rui$sufixo na tabela PESSOA e salve." -ForegroundColor Cyan
Read-Host "Enter depois de salvar" | Out-Null
Test-Step "o rui continua sem escrever (403)" ((Write-Msg $rui $geral) -eq 403)
Test-Step "a lia volta a escrever (201)" ((Write-Msg $lia $geral) -eq 201)
Confirm-Step "o diálogo abriu com o que estava salvo (o cargo de membro marcado)"

Write-Host ""
Write-Host "4. Abra as Restrições de novo, desmarque tudo e salve." -ForegroundColor Cyan
Read-Host "Enter depois de salvar" | Out-Null
Test-Step "o rui volta a escrever (201)" ((Write-Msg $rui $geral) -eq 201)

Write-Host ""
Write-Host "Parte 2: você é membro" -ForegroundColor Cyan
$dona = New-User "dona$sufixo"
$nome = "Restrições $sufixo"
$outro = (Invoke-Api POST "/guilds" @{ name = $nome } $dona).Body
$o = $outro.id
$convite = New-Invite $o $dona
$avisos = (Invoke-Api POST "/guilds/$o/channels" @{ name = "avisos"; kind = "text" } $dona).Body.id
$geral2 = Get-Geral $dona $o
Write-Host "5. No app, entre no servidor pelo convite e abra o # geral:"
Write-Host "   $convite" -ForegroundColor Yellow
Read-Host "Enter quando estiver no # geral" | Out-Null
$voce = @(@((Invoke-Api GET "/guilds/$o/members" $null $dona).Body) | Where-Object { -not $_.is_owner })
if ($voce.Count -ne 1) { throw "Esperava você entre os membros de '$nome'; achei $($voce.Count) pessoa(s) além da dona." }
$voceId = $voce[0].user.id
Confirm-Step "botão direito no # geral não abre menu (membro não restringe)"

Write-Host ""
Write-Host "6. A dona restringe o cargo de membro no # geral. Olhe a caixa de mensagem." -ForegroundColor Cyan
Read-Host "Enter para restringir" | Out-Null
$membros = @{ target = @{ role = "member" }; deny_send = $true; deny_modify = $false }
Test-Step "a dona restringe os membros (200)" ((Set-Restricoes $dona $geral2 @($membros)) -eq 200)
Confirm-Step "a caixa desligou na hora, com 'Você não pode escrever neste canal'"
Confirm-Step "no # avisos a caixa continua ligada (abra e volte para o # geral)"

Write-Host ""
Write-Host "7. A dona tira a restrição." -ForegroundColor Cyan
Read-Host "Enter para tirar" | Out-Null
Test-Step "a dona tira a restrição (200)" ((Set-Restricoes $dona $geral2 @()) -eq 200)
Confirm-Step "a caixa do # geral religou"

Write-Host ""
Write-Host "8. Agora a dona restringe só você no # geral." -ForegroundColor Cyan
Read-Host "Enter para restringir" | Out-Null
$so = @{ target = @{ user = $voceId }; deny_send = $true; deny_modify = $false }
Test-Step "a dona restringe você (200)" ((Set-Restricoes $dona $geral2 @($so)) -eq 200)
Confirm-Step "a caixa do # geral desligou de novo"
Test-Step "a dona tira de novo (200)" ((Set-Restricoes $dona $geral2 @()) -eq 200)
Confirm-Step "e religou"

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nRestrições no app desktop (governanca 06) OK." -ForegroundColor Green
