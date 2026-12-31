# Controle remoto da tela (estilo TeamViewer e AnyDesk)

Status: ready-for-agent
Prioridade: média (25; o Nilton pediu para começar em 21/12/2026)
Depende de: nada (a tela e a chamada já rodam no Nexus desde a v0.27.0)
Bloqueia: `jogo-remoto` (reaproveita a permissão e o envio de comandos)

Reescrita em 21/12/2026. O rascunho anterior era para o LiveKit, que saiu do projeto. O que está
como **[palpite]** é julgamento a confirmar por teste ou pelo Nilton.

## Objetivo

Quem compartilha a tela (o **host**) entrega o mouse e o teclado do computador a uma pessoa que
está assistindo (o **convidado**). O host autoriza cada vez e corta quando quiser.

## Como a pessoa usa

1. O host compartilha uma **tela inteira** ou uma **janela** (ver "Só uma janela"), no canal de voz ou na chamada privada.
2. O convidado assiste e clica em **Pedir controle**, na barra da tela assistida.
3. O host vê "Bia quer controlar o seu computador", com o que isso permite, e escolhe **Permitir**
   ou **Recusar**. Sem resposta em 30 s, vale como recusa. O host também pode oferecer o controle
   pelo menu de quem está assistindo; o convidado ainda clica para começar.
4. O convidado clica na imagem e passa a usar o mouse e o teclado. Uma borda na imagem mostra que o
   teclado está indo para o outro computador; **Ctrl+Alt+Shift+Q** solta o teclado sem encerrar.
5. No host, uma faixa pequena, por cima de tudo, diz "Bia está controlando" com o botão **Parar**.
   Ela some sozinha (ver "A faixa se esconde"). O atalho **Ctrl+Alt+Shift+F11** faz o mesmo de
   qualquer lugar, com a faixa à vista ou não.
6. Acaba quando qualquer um dos dois para, quando o compartilhamento termina, quando o convidado
   deixa de assistir ou quando um dos dois sai ou cai da chamada. Voltar pede autorização de novo.

Uma pessoa controla por vez. Um pedido com outra pessoa no controle avisa que está ocupado.

## O que entra em cada versão

| | O quê |
| --- | --- |
| **Primeira versão** | Pedir, permitir e cortar; mouse (mover, clicar, arrastar, rolar) e teclado; a faixa e o atalho do host; aviso nas janelas que não dá para controlar |
| **Segunda versão** | Área de transferência de texto; cursor desenhado no convidado, sem o atraso do vídeo |
| **Fora, sem data** | Acesso sem ninguém no host, transferência de arquivos, controlar o UAC e a tela de bloqueio, gamepad (é o `jogo-remoto`) |

## Regras de segurança

Controlar o mouse e o teclado é ter o computador inteiro. Estas regras não têm opção para
desligar:

- Só um clique do host libera, e a liberação vale para aquele compartilhamento. Não existe
  "sempre permitir esta pessoa".
- **O app do host decide.** Ele confere quem mandou cada comando e se essa pessoa está liberada
  naquele momento. O servidor também só repassa comandos de quem foi liberado, como segunda barreira.
- A identidade vem da conexão: o Nexus carimba o remetente. O que o convidado escrever sobre si na
  mensagem é ignorado.
- **O convidado não mexe no próprio Call do host.** Clique e rolagem sobre uma janela do Call são
  descartados, e um arrasto não entra nela. A moldura fica livre (mover, redimensionar, minimizar),
  para tirar a janela da frente; o X, não. Com o Call em primeiro plano, só passam as teclas que
  levam para fora dele (Windows, Alt+Tab, Ctrl+Esc, Ctrl+Shift+Esc). Assim ele não aceita pedidos nem escreve em nome do host pelo app. O mouse olha só a janela sob o cursor:
  o host acabou de clicar em Permitir, então o Call sempre começa em primeiro plano.
- O corte vive no host, numa thread própria: funciona com a rede caída ou a janela do Call travada.
  Se o atalho não puder ser registrado (outro programa já o usa), o controle não começa e o app
  diz por quê.
- **O host tem prioridade.** Mexeu no mouse ou no teclado de verdade, os comandos do convidado
  pausam por 1 s **[palpite]**.
- Nenhuma tecla fica presa: ao cortar, cair ou perder o foco, o host solta tudo o que o convidado
  tinha apertado.
- O log do host guarda quem controlou, quando começou e por que acabou. Nunca as teclas.

O risco que sobra é o golpe do "suporte técnico", em que alguém convence a pessoa a permitir. O
texto do pedido diz com clareza: "Bia vai poder abrir, apagar e digitar qualquer coisa".

## O que o Windows não deixa

- **Janelas de administrador.** O `SendInput` só alcança programas do mesmo nível de permissão ou
  menor, e [não informa que foi barrado por isso](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-sendinput).
  O app precisa comparar o nível da janela em primeiro plano com o dele e avisar os dois lados:
  "esta janela é de administrador; o Call não consegue controlá-la".
- **O UAC e a tela de bloqueio.** Ficam numa área separada do Windows. O AnyDesk sem elevação
  [tem o mesmo limite](https://support.anydesk.com/docs/administrative-privileges-and-elevation-uac):
  a tela apaga até a pessoa responder no computador. Passar disso exige um serviço do Windows
  instalado com administrador; o nosso instalador é por usuário, sem administrador.
- **Ctrl+Alt+Del** não chega ao app do convidado nem pode ser imitado no host.
- **Jogos com antitrapaça** podem ignorar ou punir comandos sintéticos.
- **Antivírus** podem desconfiar de um programa sem assinatura que lê o teclado e injeta comandos
  **[palpite]**. Conta a favor da `assinatura-do-instalador`.

## Como funciona

### O caminho dos comandos

Convidado → Nexus → host, pela conexão da chamada. Já existe um canal de dados confiável chamado
"controle", aberto pelo servidor em toda conexão e ainda sem uso.

| O quê | Por onde | Por quê |
| --- | --- | --- |
| Pedir, permitir, recusar, encerrar | Sinalização (WebSocket) | O servidor precisa saber quem está liberado |
| Cliques, teclas, rolagem | Canal "controle", confiável e em ordem | Um clique perdido ou repetido estraga o uso |
| Movimento do mouse | Canal novo "ponteiro", sem reenvio e sem ordem | Uma posição velha não serve; reenviar só atrasa |

- Todo clique leva a posição junto: perder um movimento nunca faz clicar no lugar errado.
- Uma sequência única numera os dois canais, e o host descarta movimento mais velho que o último
  clique.
- O movimento sai no máximo a cada 8 ms, só com a posição mais nova.
- Com tecla ou botão apertado, o convidado manda um sinal a cada 300 ms. Sem nada por 1 s, o host
  solta tudo.
- O servidor limita a quantidade e o tamanho das mensagens de cada pessoa.

### Coordenadas

O convidado manda a posição como fração da imagem (0 a 65535 em cada eixo), já sem as faixas pretas.
O host converte para o monitor compartilhado dentro da área de trabalho inteira
(`MOUSEEVENTF_ABSOLUTE` com `MOUSEEVENTF_VIRTUALDESK`). Funciona com resoluções e escalas diferentes,
vários monitores e monitor à esquerda do principal. O ponteiro não sai do monitor compartilhado.

### Teclado

Vai o **código físico da tecla**, e o layout do host decide o caractere, como se o teclado estivesse
ligado nele. Atalhos funcionam sempre. Com layouts diferentes (ABNT2 num lado, US no outro), alguns
símbolos trocam; mandar o caractere fica para depois, se incomodar.

Alt+Tab e a tecla Windows só chegam ao outro computador com um gancho de teclado no convidado. Ele
existe só enquanto o convidado controla e a janela do Call está em foco.

### Só uma janela

Pedido do Nilton em 26/12/2026. A primeira versão só aceitava a tela inteira, porque Alt+Tab e a tecla
Windows sairiam da janela na hora. Quem aplica os comandos é o app do host, então ele mesmo os barra:

- **O que é da janela:** ela, as que ela abriu (os diálogos têm dono) e os menus dela. Outra janela do
  mesmo programa não é: transmitir uma pasta não entrega as outras, nem a barra de tarefas, que são do
  mesmo programa.
- **Mouse.** A posição na imagem vira um ponto da janela, onde ela estiver. Clique e rolagem só valem
  se o que está naquele ponto for dela. O convidado a vê inteira mesmo coberta, então o clique dele a
  traz para a frente antes; se está minimizada, ele a restaura.
- **Arrastar a janela.** Enquanto há um botão apertado, a conta usa o lugar de quando ele desceu: a
  janela anda junto do ponteiro, e a conta com o lugar novo a faria fugir.
- **Teclado.** Só com a janela em primeiro plano, conferido a cada tecla. Não passam a tecla Windows,
  Alt+Tab, Alt+Esc, Ctrl+Esc, Ctrl+Shift+Esc nem as teclas que abrem programas ou desligam o PC. O
  menu de atalhos do convidado avisa que só vale com a tela inteira.
- **O que isso não é.** Não é uma cerca em volta do programa: pelo diálogo de abrir arquivo, por uma
  pasta ou por um terminal dá para chegar a quase tudo. A pergunta ao host diz isso.
- **Programas de administrador.** A pergunta não oferece; se a janela for de um, a faixa oferece
  Liberar no primeiro clique.
- **Menus e diálogos na imagem.** São janelas à parte, e a captura de uma janela só não os mostrava. Do
  Windows 11 24H2 em diante o app pede ao Windows para incluí-los. Medido num Windows Server 2025 em
  26/12/2026: a imagem não muda de tamanho nem de lugar, e o que sai da borda da janela é cortado. O
  mouse também não alcança o que está fora. Em Windows mais antigos eles funcionam, mas não aparecem.

Nada muda no Nexus: um app antigo já consegue pedir o controle da janela de quem tem a versão nova.

### Onde mexe

| Lugar | Mudança |
| --- | --- |
| `nexus-proto` | Mensagens de pedir, responder e encerrar; o formato dos comandos; um campo no `Entrar` que diz se o app entende controle, como o `recebe_camera` |
| `nexus-transporte` | Canal sem reenvio na interface `Conexao` (o `str0m` já oferece), com teste no contrato |
| `nexus-sfu` | Quem está liberado para quem, repasse com o remetente carimbado, limite de taxa |
| `nexus-cliente` | Métodos e avisos do controle |
| `desktop/src/remote.rs` | A máquina de estados da permissão, coordenadas e botões apertados, sem Windows: tudo testável no Linux |
| `desktop/src/remote/windows.rs` | `SendInput`, gancho de teclado, faixa do host, botões e avisos |

A faixa do host é uma janela pequena do Windows com thread própria, porque o app usa uma janela só
do iced e ela pode estar minimizada.

Versões antigas do app seguem funcionando: quem não entende controle não recebe pedidos, e o botão
aparece desligado com o motivo. O banco e a API do Call não mudam. O servidor do Nexus precisa de
deploy antes da release do app.

## Atraso

O que a pessoa sente é o comando ir e a imagem voltar. A ida é pequena perto do vídeo. Meta
**[palpite]**: do clique à imagem mudar, até 100 ms na rede local. A segunda issue já mede isso; se
passar muito, o gargalo é o vídeo, e a conversa volta para a tela, não para o controle.

## Ordem do trabalho

1. **Nexus:** protocolo, canal sem reenvio, regra de quem está liberado, repasse. Testes na rede
   simulada.
2. **Permissão e mouse no app:** pedir, permitir, cortar, a faixa e o atalho, mover, clicar e rolar.
   Medir o atraso.
3. **Teclado:** códigos físicos, gancho, teclas presas, prioridade do host.
4. **Limites do Windows:** aviso de janela de administrador, antivírus, vários monitores e escalas.
5. **Segunda versão:** cada item da tabela vira uma issue própria.

O corte sai junto do mouse, na 2: em nenhum momento existe controle sem o corte.

## Plano de testes

Automatizados:

- Permissão: cada transição; comando de quem não foi liberado cai no servidor e no host; parar de
  compartilhar, deixar de assistir, sair e cair revogam; dois pedidos ao mesmo tempo.
- Rede simulada com 5% de perda e reordenação: cliques e teclas chegam todos, uma vez e em ordem;
  movimento atrasado é descartado.
- Coordenadas: faixas pretas, escalas, monitor à esquerda (posição negativa), cantos.
- Teclas: queda com Ctrl apertado solta o Ctrl; autorrepetição não acumula.
- App antigo na mesma sala não recebe nada novo e continua na chamada.

Funcional no Windows (`scripts/teste-controle-remoto.ps1`), com dois computadores: recusar; permitir
e digitar no Bloco de Notas; cortar pelo atalho e pela faixa com o Call minimizado; puxar o cabo no
meio de um arraste; abrir o Gerenciador de Tarefas e ver o aviso; tentar clicar no Call do host.

Aceite: controlar o computador de outra pessoa por 30 minutos, com o corte funcionando todas as
vezes.

Regressão: sem ninguém controlando, nenhum gancho existe e a CPU da tela e do jogo não muda.

## Decisões do Nilton (21/12/2026)

- **Alcance da primeira versão:** com o host presente, que permite cada vez, e sem janelas de
  administrador. O instalador não muda. Janelas de administrador e o acesso sem ninguém no
  computador podem entrar depois.

## Decisões do Nilton (22/12/2026), depois do primeiro teste

- O convidado move a janela do Call do host.
- Permitir em verde e Recusar em vermelho.
- Atalhos como Ctrl+Shift+Esc vão para o computador controlado: pelo teclado ou pelo menu de atalhos.
- O host pode incluir os **programas de administrador** em cada permissão. O Call abre um ajudante
  como administrador, com a confirmação do Windows, só para aquele controle; o app em si não muda de
  nível e a chamada não cai (`desktop/src/remote/admin.rs`).
- Oferecer o controle abre uma pergunta no host, com o que isso permite, e outra no convidado. O
  aceite começa na hora: o host já permitiu ao oferecer. A pergunta do convidado é um popup no meio
  da janela, "Fulano oferece para controlar a tela", também para quem ainda não assiste: Recusar só
  fecha, e Aceitar abre a tela e começa o controle (segundo teste, 22/12).

## Pedido do Nilton (24/12/2026): janelas que não respondem

O PowerShell e o Winhance, abertos como administrador, não respondiam, e nada no app dizia por quê.
Quando um clique, a rolagem ou uma tecla do convidado vai para uma janela com mais permissão que o
Call, a faixa troca o texto por "Janela de administrador. Liberar?", com o botão **Liberar**. Ele
chama a confirmação do Windows e troca o controle em andamento pelo do ajudante, sem encerrar. Se a
pessoa não confirmar, tudo segue como estava. Quem controla lê o mesmo aviso na imagem, e não alcança
o botão. O [TeamViewer](https://www.teamviewer.com/en/global/support/knowledge-base/teamviewer-remote/remote-control/request-administrator-permissions-during-active-session/)
também eleva no meio da sessão. Dispensar a confirmação exigiria o app
[assinado e em Arquivos de Programas](https://learn.microsoft.com/windows/win32/winauto/uiauto-securityoverview)
(`uiAccess`) ou um serviço instalado: fora por enquanto.

O UAC e a tela de bloqueio continuam fora: ficam numa área separada do Windows, e quem está no
computador responde. Para abrir algo como administrador sem o UAC, o convidado usa o Gerenciador de
Tarefas (Executar nova tarefa, com privilégios de administrador).

## Pedido do Nilton (30/12/2026): a faixa se esconde

Como os controles da chamada na tela cheia: a faixa fica 5 segundos ao abrir, some, e volta quando o
host encosta o mouse na beirada de cima da tela. Fica enquanto o mouse está ali ou nela, e some 3
segundos depois que ele sai. O mouse do convidado não a chama, para ela não cobrir as abas e os
menus que ele usa no alto da tela. Com "Janela de administrador. Liberar?", ela aparece sozinha.
Escondida, o atalho do corte continua valendo (`Reveal`, em `desktop/src/remote.rs`).

No mesmo dia ele pediu as opções da transmissão na faixa, para não abrir o Call: **Parar de
transmitir**, a **qualidade** (só as que mudam a imagem daquela tela) e **o que está no ar** (as telas
e as janelas abertas, com o que está no ar marcado). O **Parar o controle** fica separado, à direita.

- Trocar a qualidade não mexe no controle. **Trocar o que está no ar também não o encerra** (pedido do
  Nilton na mesma noite; antes encerrava): o mouse, o teclado e a faixa passam para a tela ou janela
  nova, pela faixa ou pelo Call. O menu e a pergunta da permissão dizem isso, porque ir de uma janela
  para a tela inteira aumenta o que o convidado alcança. O convidado não consegue trocar.
- Na troca, o que ele segurava é solto, e as ações dele param por 1 segundo: o clique que vinha a
  caminho mirava na imagem de antes. A faixa aparece de novo, no monitor do que está no ar agora.
- Trocar enquanto a permissão ainda está abrindo cancela, e uma oferta sem resposta deixa de valer:
  elas eram para o que estava no ar. O som segue como estava.
- Com um menu aberto, a faixa não some. O convidado não clica nela nem nos menus.
- Com "Janela de administrador. Liberar?", os botões da transmissão dão lugar à pergunta.
- Quando a faixa é do ajudante de administrador, os pedidos voltam ao app pelo canal dele
  (`Change`), e o app manda o que passou a estar no ar. O app confere tudo contra as listas dele.

### A barra sem ninguém controlando (30/12/2026)

Ele pediu a mesma faixa para quem só transmite. Ela abre com a transmissão, dá lugar à do controle
quando ele começa e volta quando ele acaba (`Bar`, em `remote.rs`; `Call::sync_bar`, em `voice.rs`).

- Tem a qualidade, o que está no ar e **Parar de transmitir**. Não há atalho nem ganchos do mouse e do
  teclado: eles servem para separar o host do convidado, e atrasariam o mouse de quem joga.
- Aparece por 5 segundos e volta com o mouse **parado** no alto da tela (cerca de meio segundo), só no
  trecho onde ela abre. Quem passa pelas abas do navegador ou fecha uma janela no canto não a chama.
- Com um jogo em tela cheia exclusiva ela não aparece, porque uma janela por cima o minimizaria. Em
  tela cheia sem borda, aparece.
- Com a tela inteira no ar, quem assiste a vê enquanto ela está à vista. Dá para escondê-la da captura
  (`WDA_EXCLUDEFROMCAPTURE`), mas trapaças de jogo usam o mesmo recurso, e um antitrapaça poderia
  estranhar (hipótese, não testada).

## Pedido do Nilton (26/12/2026): o que se digita sai na tela controlada

**O defeito.** O teclado existe desde a primeira versão, mas não chegava ao outro computador. O
winit, que abre a janela do Call, registra o teclado cru (raw input) do processo, e o Windows
[deixa de chamar o gancho de teclado de um processo assim](https://stackoverflow.com/questions/13128692)
enquanto a janela dele está em foco: justo quando a pessoa digita sobre a imagem. A borda ficava
verde e nada ia; só o menu de atalhos funcionava, porque não passa pelo gancho. No host, pelo mesmo
motivo, mexer no mouse ou no teclado com o Call em foco não pausava o convidado.

**A correção.** Ao abrir os ganchos, o Call tira o registro do teclado e do mouse crus, que o iced
não usa.

**Como fica para quem usa:**

- Clicar na imagem leva o teclado junto, com a borda verde. Letras, acentos, atalhos, Alt+Tab e a
  tecla Windows agem no computador controlado, e nada neste.
- Clicar fora da imagem, ou Ctrl+Alt+Shift+Q, traz o teclado de volta. Trocar de janela para o envio
  e solta o que estava apertado.
- O Push-to-Talk e as teclas de atender e recusar chamada continuam valendo neste computador, e não
  vão para o outro: dá para falar enquanto controla.
- O teclado não vai sozinho quando o controle começa: quem estava escrevendo no chat mandaria o
  texto para o outro computador.

**Aceite.** O teste `what_is_typed_over_the_call_goes_to_the_other_computer`, num Windows de verdade
(`controle-windows.yml`), falha sem a correção. Entre dois computadores, a parte 5 do
`scripts/teste-controle-remoto.ps1`.

## Propostas que ele ainda pode mudar

- Os atalhos (Ctrl+Alt+Shift+F11 corta, Ctrl+Alt+Shift+Q solta o teclado). O corte era F12, mas
  [o Windows reserva essa tecla para depuradores](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-registerhotkey).
- A pausa de 1 s quando o host mexe, ou os dois usarem ao mesmo tempo.
