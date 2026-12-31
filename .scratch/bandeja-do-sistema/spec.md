# O Call ao lado do relógio, e um só por vez

Status: ready-for-human
Prioridade: média (32; importante, não urgente)
Pedido do dono em 09/12/2026 (o ícone com abrir e sair da conta) e em 31/12/2026 (fazer agora, com
uma instância só: abrir de novo traz a que já existe). Revista e feita em 31/12/2026, na 0.35.0. A
versão antiga desta spec está no histórico do git.
Ajuda: `chamada-privada` (a chamada toca mesmo com a janela fechada).

## Decidido

| O quê | Decisão | De quem |
| --- | --- | --- |
| O X da janela | Esconde o Call, com um ajuste para voltar a fechar | Dono, 31/12 |
| Abrir o Call com ele já aberto | Traz a janela que já existe | Dono, 31/12 |
| Clique no ícone | Um clique abre | Agente |
| Tamanho ao voltar | O de antes, inclusive maximizada | Agente |
| "Fechar o Call" no menu | Entra | Agente |
| Silenciar e sair da chamada pelo menu | Ficam de fora por enquanto | Agente |
| Iniciar com o Windows | Fora desta spec | Agente |

## O ícone

- Aparece ao abrir o app e some ao fechar. O ponto vermelho aparece com mensagem privada não lida, e
  segue o ajuste do ícone da barra de tarefas.
- A dica do mouse diz `Call (@usuário)` e quantas mensagens privadas faltam ler.
- Um clique traz a janela para a frente. O botão direito abre o menu:

| Item | Quando aparece | O que faz |
| --- | --- | --- |
| Abrir o Call | Sempre | Traz a janela, mesmo escondida ou minimizada |
| Sair da conta | Só com a conta aberta | O mesmo do botão de Configurações > Conta, e mostra a janela. Numa chamada, pergunta antes |
| Fechar o Call | Sempre | Encerra o app; a versão nova já baixada se instala aí |

## O X da janela

- Esconde a janela. Mensagens, chamadas e a chamada em andamento continuam.
- Na primeira vez, um aviso conta que o Call continua aberto e como fechar de vez. É uma vez só, porque
  o Windows 11 guarda os ícones novos atrás da setinha "^" e, com o menu dela desligado, não os mostra
  em lugar nenhum. O aviso e Configurações > Notificações dizem onde ligar o ícone (0.36.1).
- Fecha o app, como antes, em três casos: o ajuste está desligado (Configurações > Notificações > "Ao
  fechar a janela"), ninguém entrou na conta, ou o ícone não pôde ser criado.
- Uma chamada recebida mostra a janela, se "Mostrar a chamada recebida por cima dos outros apps" estiver
  ligado. Desligado, só toca: um clique no ícone abre, e as teclas de atender e recusar valem.
- Fechar ou esconder não sai da conta.

## Um Call por vez

- O segundo processo avisa o primeiro e termina, sem abrir janela. O primeiro traz a dele.
- Vale por sessão do Windows: outra pessoa, com o usuário dela, abre o dela.
- Se o app travar ou for encerrado, a trava some com ele.
- O atualizador reabre o app normalmente, porque o processo antigo já terminou.
- O ajudante de administrador do controle remoto (`--controle-admin`) não passa pela trava.
- Com a variável `CALL_API_URL` não há trava: os testes abrem dois Calls no mesmo computador.
- O exe de teste de um PR também é um Call: com o instalado aberto, ele só chama a janela do instalado.
  Feche o instalado antes, pelo menu do ícone.

## Defeito antigo corrigido junto

O pedido de fechar a janela nunca chegava ao código do app: em `desktop/src/main.rs`, o
`exit_on_close_request(false)` vinha antes do `.window(...)`, que o desfazia. Por isso a instalação da
versão nova ao fechar o app também não acontecia; a versão nova só entrava na abertura seguinte.

## Como foi feito

- `desktop/src/tray.rs`: o ícone e o menu, pela `tray-icon` 0.24.2. Da 0.25 em diante ela pede Rust
  1.90, acima do mínimo do Call (1.88).
- `desktop/src/single.rs`: um evento nomeado do Windows serve de trava e de campainha.

## Testes

- Automáticos: a dica, o desenho do ícone, quando o X esconde, o ajuste gravado e, só no Windows, a
  instância única (`.github/workflows/controle-windows.yml`).
- À mão, no Windows: `scripts/teste-desktop-bandeja.ps1`. Falta rodar.
