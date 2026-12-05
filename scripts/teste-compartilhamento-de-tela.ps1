# Teste do compartilhamento de tela no app desktop (compartilhamento-de-tela 01): compartilhar a
# tela inteira e uma janela, outra pessoa assistir, parar de assistir e voltar, entrar no meio e já
# ver o selo, a janela compartilhada fechar e o compartilhamento parar sozinho, e sair da voz
# compartilhando. Na chamada privada, o mesmo pelo bloco.
#
# Duas janelas do app na mesma máquina, com duas contas: a Ana pelo endereço 127.0.0.1 e a Bia
# por localhost. O app guarda uma sessão por endereço da API, então as duas não se misturam.
#
# Uso (com `docker compose up -d` e `cargo run -p call-server` em outro terminal):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-compartilhamento-de-tela.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-compartilhamento-de-tela.ps1 -Porta 3001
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
$guild = (Invoke-Api POST "/guilds" @{ name = "Tela $sufixo" } $tokenAna).Body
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
Write-Host "   Na $bia, aceite o pedido de amizade da $ana em Amigos. Nas duas, abra o servidor 'Tela $sufixo'."
Write-Host "   A $ana entra no canal de voz. Deixe a $bia fora da voz por enquanto."
Read-Host "Enter quando estiver assim" | Out-Null
Confirm-Step "no painel de voz da $ana, entre 'Voz conectada' e o telefone vermelho, há um botão com um monitor (passe o mouse: 'Compartilhar a tela')"

Write-Host ""
Write-Host "2. A tela inteira." -ForegroundColor Cyan
Write-Host "   Na $ana, clique no monitor."
Confirm-Step "abriu, por cima do app, o diálogo 'Compartilhar a tela', com 'tela' Tela 1 (e as outras telas) no alto e as janelas abertas embaixo, cada uma com 'janela'"
Write-Host "   Clique em 'Tela 1'."
Confirm-Step "o diálogo fechou, o painel de voz mostra 'Compartilhando a tela' em verde, o monitor ficou verde ('Parar de compartilhar') e a sua linha no canal de voz tem um selo vermelho 'AO VIVO'"
Confirm-Step "o Windows mostra a borda amarela de captura em volta da tela"

Write-Host ""
Write-Host "3. Entrar no meio e assistir." -ForegroundColor Cyan
Write-Host "   Agora a $bia entra no canal de voz."
Confirm-Step "na $bia, a linha da $ana no canal de voz tem o 'AO VIVO' (passe o mouse: 'Assistir à tela')"
Write-Host "   Na $bia, clique no 'AO VIVO'."
Confirm-Step "na $bia, o meio do app mostra 'Tela de $ana' e, em poucos segundos, a tela da $ana, legível e sem distorcer"
Confirm-Step "mexer numa janela na tela da $ana aparece na $bia com menos de 1 s de atraso"
Write-Host "   Na $bia, clique em 'Parar de assistir', depois no 'AO VIVO' de novo."
Confirm-Step "parar voltou para as mensagens, e assistir de novo trouxe a tela de volta"
Write-Host "   Na $bia, vá para Amigos e volte ao servidor."
Confirm-Step "em Amigos a tela some; de volta ao servidor, ela continua lá"

Write-Host ""
Write-Host "4. Uma janela, e ela fechar." -ForegroundColor Cyan
Write-Host "   Abra o Bloco de Notas e escreva algo. Na $ana, clique no monitor verde para parar."
Confirm-Step "na $ana o 'AO VIVO' e o 'Compartilhando a tela' sumiram; na $bia, a tela sumiu e voltaram as mensagens"
Write-Host "   Na $ana, clique no monitor e escolha a janela do Bloco de Notas. Na $bia, assista."
Confirm-Step "na $bia aparece só a janela do Bloco de Notas, e o que você digita nele aparece"
Write-Host "   Feche o Bloco de Notas (sem salvar)."
Confirm-Step "em poucos segundos, na $ana o compartilhamento parou sozinho, e na $bia a tela sumiu"

Write-Host ""
Write-Host "5. Sair da voz compartilhando." -ForegroundColor Cyan
Write-Host "   Na $ana, compartilhe a Tela 1 de novo, a $bia assiste, e a $ana sai da voz (telefone vermelho)."
Confirm-Step "na $bia a tela sumiu e a $ana saiu da lista; a borda amarela do Windows sumiu"
Write-Host "   A $bia sai da voz também."

Write-Host ""
Write-Host "6. Na chamada privada." -ForegroundColor Cyan
Write-Host "   Na $ana, abra Amigos, a conversa com a $bia, e ligue. Atenda na $bia."
Read-Host "Enter quando estiverem em chamada" | Out-Null
Confirm-Step "nos controles embaixo da faixa, entre o som e o desligar, há o monitor"
Write-Host "   Na $ana, compartilhe a Tela 1."
Confirm-Step "no bloco da $ana, nas duas janelas, aparece o 'AO VIVO' (na $ana só o selo, na $bia um botão)"
Write-Host "   Na $bia, clique no 'AO VIVO' do bloco da $ana."
Confirm-Step "na $bia a faixa mostra a tela da $ana no lugar dos blocos, com 'Parar de assistir'"
Write-Host "   Na $ana, pare de compartilhar."
Confirm-Step "na $bia os dois blocos voltaram"
Write-Host "   Desliguem e fechem as duas janelas."

Write-Host ""
Write-Host "Se algo falhou, mande as linhas 'tela:' e 'voz:' do %APPDATA%\Call\log.txt."
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
