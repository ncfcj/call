# Não lidas nas conversas e o ponto no ícone do app

Status: ready-for-agent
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
