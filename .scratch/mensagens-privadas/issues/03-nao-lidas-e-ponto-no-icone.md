# Não lidas nas conversas e o ponto no ícone do app

Status: ready-for-human
Prioridade: alta (4)
Depende de: 02 (conversas privadas).

## O que fazer

- **Não lidas:**
  - a última mensagem lida de cada conversa fica guardada no `config.txt` do desktop (local, por
    computador).
  - A lista de conversas mostra o número de não lidas, e o item "Amigos" da barra ganha um ponto
    quando há alguma.
  - Ao abrir o app, compara com o id da última mensagem que o `GET /dms` traz.
  - A conta de não lidas e a ordem da lista ficam no `core`, puras.
- **Ponto no ícone:** com mensagem privada não lida, o ícone do Call na barra de tarefas do Windows
  ganha um ponto (overlay icon, `ITaskbarList3::SetOverlayIcon`). O ponto sai quando a pessoa lê.
  - Conferir antes se o iced 0.14 dá o HWND da janela. Se não der, o fallback é piscar o botão da
    barra de tarefas (`window::request_user_attention`), registrado na issue.
- A notificação do Windows (toast) fica para depois, numa spec própria.

## Como conferir

- Testes de unidade no `core`: a contagem e a ordem.
- `scripts/teste-desktop-mensagens-privadas.ps1`, com os passos novos:
  - com o app minimizado, uma mensagem nova põe o ponto no ícone;
  - abrindo a conversa, o ponto e o contador somem;
  - fechando e abrindo o app, o que não foi lido continua contado.

## Comments

- 03/12/2026 (agente): feito na branch `nao-lidas-03`, v0.14.0.
  - O iced 0.14 dá o HWND (`window::run`), então o ponto vai pelo `ITaskbarList3::SetOverlayIcon`
    (`desktop/src/taskbar.rs`), sem o fallback de piscar.
  - `read.<conversa>=<mensagem>` no `config.txt`. A contagem é `call_core::unread_count`, sobre a
    página carregada (até 50): com mais que isso sem ler, mostra 50.
  - A ordem da lista ficou onde já estava, pura e testada: `desktop/src/friends.rs::by_recent`.
  - Lida = conversa na tela com a janela em foco. Minimizado, a mensagem nova conta como não lida.
  - Conversa sem registro de leitura (as da 0.13.0) conta todas as mensagens do amigo como não
    lidas uma vez; abrir a conversa zera.
- 03/12/2026 (agente), depois do primeiro teste:
  - o ponto vem do `desktop/assets/dot.svg`, desenhado (resvg) no tamanho do ícone pequeno na
    escala da tela; antes era um círculo de 16 px sem suavização, que o Windows esticava.
  - Conversa com ex-amigo não conta para o ponto: ela não aparece na lista, e não tem como ser lida.
  - O "1 em vez de 2" era o script: um login por chamada estourava o limite de login (10 por IP) e
    a mensagem do teo não saía. Agora o token fica guardado e o envio é conferido.
- 03/12/2026 (usuário), a pedido no teste: o número de não lidas no ícone da barra de tarefas
  (até "9+") e no botão de Amigos (o total das conversas); ponto no ícone do servidor com canal
  não lido; e a aba Notificações (antes Avisos) nas Configurações, que desliga cada um dos três (`alert_servers`,
  `alert_friends`, `alert_taskbar` no `config.txt`).
- 03/12/2026 (agente): o número usa a Noto Sans Bold embutida, cortada nos dígitos e no "+"
  (`desktop/assets/digits.ttf`, 2,9 KB, OFL sem nome reservado, licença em `digits-OFL.txt`),
  em vez da Segoe UI do Windows.
- 03/12/2026 (usuário): o número do botão de Amigos soma as não lidas e os pedidos recebidos (no
  lugar do ponto do pedido), e o "Amigos" no alto da coluna virou botão que abre os pedidos.
