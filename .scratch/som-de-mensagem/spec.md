# Som de mensagem nova

Status: ready-for-human
Prioridade: média (42)
Depende de: nada. Reaproveita o som de entrada e saída (`desktop/src/chime.rs`) e a aba
Notificações.

## Objetivo

Quando alguém manda uma mensagem e você não está vendo a conversa, o Call toca um som curto. Hoje a
mensagem só aparece como ponto ou número, e quem está em outro app não percebe.

## Quando toca

Toca quando chega uma mensagem de outra pessoa, numa conversa privada ou num canal de texto de
qualquer servidor seu, a não ser que:

| Situação | Toca? | Por quê |
| --- | --- | --- |
| A conversa está aberta e a janela em foco | Não | Você já está lendo |
| A conversa está aberta, mas a janela está atrás ou minimizada | Sim | Você não está vendo |
| A conversa está aberta atrás da tela cheia de quem você assiste | Sim | Idem |
| Você mandou, deste ou de outro computador | Não | |
| Registro de chamada perdida ou finalizada | Não | A chamada já tocou o toque dela |
| Você está sem som (deaf) | Não | Igual aos sons de entrada e saída |
| Mensagens que chegaram com a conexão caída ou o app fechado | Não | Uma queda não vira uma rajada de sons; o número de não lidas mostra |
| Outra mensagem da mesma conversa em menos de 5 s | Não | Uma conversa animada não vira barulho. Outra conversa toca |

Vale dentro e fora de uma chamada. Só quem está com a mensagem chegando ouve: o som não vai para a
sala.

## O som

- Gerado pelo próprio app, sem arquivo para licenciar: uma nota só (Dó6), que some em 0,35 s.
- Diferente da entrada (duas notas subindo) e da saída (duas descendo), e mais baixo que elas.
- Um som só para tudo; não muda entre conversa privada e servidor.
- Sai pela saída escolhida em Configurações > Áudio, no volume do Windows para o Call.

## Configurações > Notificações

Uma seção nova, "Som de mensagem nova":

- "Tocar nas mensagens privadas", ligado;
- "Tocar nos canais de texto em servidores", ligado;
- o botão "Ouvir".

Ficam no `config.txt` deste computador (`alert_sound_private` e `alert_sound_servers`). Sem a linha
(quem já usa o app), ligados.

## Como funciona

- Só o desktop muda. O som sai do `MESSAGE_CREATE` que o app já recebe: nada novo no servidor.
- A decisão é a função pura `chime::message_sounds`, testada sem UI.
- O `MESSAGE_CREATE` não diz de que servidor é a mensagem. O app passa a carregar os canais de todos
  os servidores ao abrir, e não só os do primeiro. De quebra, o ponto de não lida passa a aparecer
  também nos servidores ainda não abertos.
- Um canal que o app não conhece (criado há pouco) conta como conversa privada se o autor é seu
  amigo, porque é assim que chega a primeira mensagem de uma conversa nova; senão, como servidor.

## Pontos de atenção

- **Caixa de som na chamada:** como nos sons de entrada, este som não passa pelo cancelamento de
  eco. Sem fone, o seu microfone pode pegá-lo.
- **Servidor movimentado:** com o app em segundo plano, um canal ativo toca a cada 5 s no pior caso.
  A saída por enquanto é desligar os servidores; silenciar um só é a issue 02.

## Fora do escopo

- A notificação do Windows (toast) com o texto da mensagem: spec própria, junto da
  `bandeja-do-sistema`.
- Som com o app fechado.
- Menções (`@você`), que ainda não existem no chat.

## Testes

- Unidade (`desktop/src/chime.rs`): cada linha da tabela que depende da decisão, os dois
  interruptores, o intervalo de 5 s, e o som curto, baixo e sem estalo. No `settings.rs`, a ida e
  volta no `config.txt`.
- À mão: `scripts\teste-desktop-som-de-mensagem.ps1`.

## Issues

1. `01-som-padrao.md`: o som, os dois interruptores e o "Ouvir" (v0.28.0).
2. `02-escolher-e-silenciar.md`: escolher um áudio seu, e silenciar um servidor ou uma conversa.
