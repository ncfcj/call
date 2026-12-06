# Teste do Esc nos diálogos do app desktop e dos diálogos que viraram modais (Fase 6d).
#
# Abre o app na API de produção (sem CALL_API_URL). Precisa de uma conta dona de um servidor com
# um canal de texto (para as restrições).
#
# Uso:
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-esc.ps1

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

Write-Host "Compilando o app (a primeira vez demora)..."
cargo build -q -p call-desktop
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
Start-Process $exe | Out-Null
Write-Host "O app abriu na janela 'Call' (veja na barra de tarefas se ficou atrás desta).`n"

Write-Host "1. Adicionar servidor." -ForegroundColor Cyan
Write-Host "   Clique no + da barra dos servidores."
Confirm-Step "o diálogo abriu por cima do app, com a sombra, e a engrenagem e os servidores não respondem ao clique"
Write-Host "   Clique no campo 'Nome do servidor', digite algo e aperte Esc."
Confirm-Step "o diálogo fechou já no primeiro Esc"

Write-Host "2. Restrições do canal." -ForegroundColor Cyan
Write-Host "   Botão direito num canal de texto do seu servidor > Restrições."
Confirm-Step "as restrições abriram como modal, por cima do chat, e o app atrás não responde ao clique"
Write-Host "   Marque uma caixa e aperte Esc. Abra de novo."
Confirm-Step "fechou sem salvar: a caixa voltou como estava"
Write-Host "   Abra de novo, marque e clique em Salvar."
Confirm-Step "salvou e fechou, como antes"

Write-Host "3. Um diálogo por cima do outro." -ForegroundColor Cyan
Write-Host "   Abra a engrenagem > Servidor > Excluir servidor (o 'tem certeza?'), e aperte Esc uma vez."
Confirm-Step "só o 'tem certeza?' fechou; as Configurações continuam abertas"
Write-Host "   Aperte Esc de novo."
Confirm-Step "as Configurações fecharam"

Write-Host "4. Os outros diálogos." -ForegroundColor Cyan
Write-Host "   Abra e feche com Esc, um de cada vez: Convite, Moderação, adicionar amigo (+ ao lado de Amigos)."
Confirm-Step "cada um fechou com um Esc"
Write-Host "   Botão direito num membro ou num servidor (o menu) e Esc."
Confirm-Step "o menu fechou"

Write-Host "5. As teclas de atalho continuam com o Esc." -ForegroundColor Cyan
Write-Host "   Configurações > Áudio > Push-to-Talk > clique para gravar a tecla e aperte Esc."
Confirm-Step "o Esc só cancelou a gravação da tecla; as Configurações continuam abertas"

Write-Host "6. Tela cheia (opcional, precisa de alguém transmitindo)." -ForegroundColor Cyan
Write-Host "   Assista a uma transmissão em tela cheia e aperte Esc. Pule com 's' se não tiver como."
Confirm-Step "saiu da tela cheia"

Write-Host ""
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
