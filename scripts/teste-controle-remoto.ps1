# Teste do controle remoto da tela (acesso-a-tela-compartilhada, etapas 2 e 3): pedir, recusar,
# permitir, usar o mouse, cortar pela faixa e pelo atalho, e o que o convidado não pode fazer.
#
# Precisa de DOIS computadores com esta versão do Call, na mesma chamada, e do Nexus com o
# controle remoto (deploy depois do PR 15 de ncfcj/nexus). Rode no computador que vai ser
# controlado (o host); o outro é o convidado.
#
# Uso:
#   powershell -ExecutionPolicy Bypass -File scripts\teste-controle-remoto.ps1

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Confirm-Step([string]$Pergunta) {
    $resposta = Read-Host "Confere: $($Pergunta)? (s/n)"
    Test-Step $Pergunta ($resposta.Trim() -eq "s")
}

Write-Host "1. Só a tela inteira pode ser controlada." -ForegroundColor Cyan
Write-Host "   Entrem os dois no mesmo canal de voz. No host, compartilhe uma JANELA. No convidado, assista."
Confirm-Step "no convidado, o botão do ponteiro está desligado e a dica diz que precisa ser a tela inteira"
Write-Host "   No host, troque para a TELA INTEIRA. No convidado, assista de novo, se parou."
Confirm-Step "o botão do ponteiro ligou, com a dica 'Pedir controle'"

Write-Host ""
Write-Host "2. Recusar e deixar vencer." -ForegroundColor Cyan
Write-Host "   No convidado, peça o controle. No host, clique em Recusar."
Confirm-Step "o convidado foi avisado de que não foi permitido, e o mouse dele não mexeu em nada aqui"
Write-Host "   Peça de novo e não responda por 30 segundos."
Confirm-Step "o pedido sumiu sozinho no host e valeu como recusa no convidado"

Write-Host ""
Write-Host "3. Permitir e usar o mouse." -ForegroundColor Cyan
Write-Host "   Peça de novo e clique em Permitir. Depois, não encoste no mouse do host."
Confirm-Step "apareceu a faixa 'está controlando o seu computador' no alto da tela compartilhada"
Write-Host "   No convidado: aponte para os quatro cantos da imagem, abra o menu Iniciar, abra uma pasta, arraste a janela dela, role a lista e use o botão direito."
Confirm-Step "o ponteiro acerta o lugar, inclusive nos cantos, e tudo isso funcionou"
Write-Host "   No convidado, ponha a tela cheia, clique na barra de tarefas do host e encoste o mouse na beirada de cima."
Confirm-Step "a barra de tarefas respondeu e os botões da chamada só apareceram em cima"

Write-Host ""
Write-Host "4. O host manda mais." -ForegroundColor Cyan
Write-Host "   Com o convidado mexendo sem parar, mexa no mouse do host."
Confirm-Step "o convidado parou de mexer e voltou cerca de 1 segundo depois"
Write-Host "   No convidado, tente clicar nos botões do Call do host, no X dele e em Parar, na faixa."
Confirm-Step "o ponteiro passa por cima, mas nenhum clique funciona ali"
Write-Host "   No convidado, arraste a janela do Call do host pela barra de título e minimize."
Confirm-Step "a janela do Call do host andou e minimizou"

Write-Host ""
Write-Host "5. Teclado." -ForegroundColor Cyan
Write-Host "   No convidado, abra o Bloco de Notas do host, clique na imagem e digite: ação, Çç, @ # / ?, com Shift e AltGr."
Confirm-Step "o texto saiu certo (com o mesmo layout de teclado nos dois) e a borda da imagem ficou verde"
Write-Host "   Ainda no convidado: Alt+Tab, tecla Windows, Ctrl+C e Ctrl+V, e segure uma letra."
Confirm-Step "tudo agiu no host, nada no convidado, e nenhuma tecla ficou presa"
Write-Host "   Aperte Ctrl+Shift+Esc. Depois, feche e mande o mesmo pelo menu do botão de teclado."
Confirm-Step "o Gerenciador de Tarefas abriu no host nas duas vezes"
Write-Host "   Aperte Ctrl+Alt+Shift+Q e digite no chat do Call do convidado."
Confirm-Step "o texto saiu no chat do convidado, e não no host"
Write-Host "   No convidado, ligue o Push-to-Talk (F8), clique na imagem e segure F8 falando."
Confirm-Step "o host ouviu a fala, e o F8 não agiu nele"
Write-Host "   No host, clique em Parar."

Write-Host ""
Write-Host "6. Oferecer e programas de administrador." -ForegroundColor Cyan
Write-Host "   No host, botão direito no convidado, Oferecer o controle. No convidado, sem assistir à tela, recuse."
Confirm-Step "o convidado viu a pergunta no meio da janela, ela fechou ao recusar, e em até 30 segundos o host soube que ele não aceitou"
Write-Host "   Ofereça de novo com 'Incluir programas de administrador'. O convidado aceita, e o host confirma no aviso do Windows."
Confirm-Step "a tela abriu e o controle começou, sem perguntar de novo ao host, e a chamada não caiu"
Write-Host "   No convidado, abra o Gerenciador de Tarefas do host, clique e digite nele, e use Executar nova tarefa com privilégios de administrador."
Confirm-Step "o Gerenciador de Tarefas obedeceu e o programa abriu como administrador"
Write-Host "   Com ele em foco, aperte Ctrl+Alt+Shift+F11 no host."
Confirm-Step "cortou, a faixa sumiu e não sobrou um segundo call-desktop.exe no Gerenciador de Tarefas"
Write-Host "   Ofereça de novo com administrador e recuse o aviso do Windows."
Confirm-Step "o controle não começou e o Call disse por quê"
Write-Host "   Abra no host um PowerShell como administrador. Permita o controle SEM incluir programas de administrador e, no convidado, tente minimizar o PowerShell."
Confirm-Step "a faixa disse 'Janela de administrador. Liberar?', e o convidado viu o aviso mas não conseguiu clicar em Liberar"
Write-Host "   No host, clique em Liberar e recuse o aviso do Windows."
Confirm-Step "o aviso do Windows apareceu na frente, a faixa voltou ao normal e o convidado segue mexendo nas janelas comuns"
Write-Host "   No convidado, tente minimizar o PowerShell de novo. No host, clique em Liberar e confirme."
Confirm-Step "o controle não acabou, e agora o convidado minimiza o PowerShell"

Write-Host ""
Write-Host "7. Cortar." -ForegroundColor Cyan
Write-Host "   Minimize o Call do host e clique em Parar, na faixa."
Confirm-Step "a faixa sumiu, o convidado não mexe mais em nada e foi avisado"
Write-Host "   Peça e permita de novo. Com o convidado arrastando uma janela, aperte Ctrl+Alt+Shift+F11 no host."
Confirm-Step "cortou no meio do arrasto e a janela não ficou presa ao ponteiro"
Write-Host "   Peça e permita de novo. Com o convidado segurando o botão do mouse, puxe o cabo de rede (ou desligue o Wi-Fi) do convidado."
Confirm-Step "em cerca de 1 segundo o botão soltou no host"

Write-Host ""
Write-Host "8. Acabar por outros caminhos." -ForegroundColor Cyan
Write-Host "   Com a rede de volta, peça e permita de novo. No host, troque só a qualidade da transmissão."
Confirm-Step "o controle continuou"
Write-Host "   No host, pare de transmitir."
Confirm-Step "a faixa sumiu e o controle acabou"
Write-Host "   Transmita a tela, peça e permita de novo. No convidado, pare de assistir."
Confirm-Step "a faixa sumiu, e assistir de novo pede permissão de novo"

Write-Host ""
Write-Host "Se algo falhou, mande as linhas 'controle remoto:' do %APPDATA%\Call\log.txt dos dois."
if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "Tudo certo." -ForegroundColor Green
