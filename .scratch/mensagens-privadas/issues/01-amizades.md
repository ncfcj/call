# Amizades: pedidos, lista de amigos e a tela inicial

Status: ready-for-agent
Prioridade: alta (4)
Depende de: nada. Spec: `.scratch/mensagens-privadas/spec.md`; ADR `docs/adr/0001`.

## O que fazer

- **Servidor:**
  - migration `friendships (requester_id, addressee_id, status pending|accepted, created_at)`,
    com um par só por dupla, em qualquer ordem.
  - Rotas:
    - `POST /friends/requests {username}`;
    - `GET /friends`, que traz os amigos e os pedidos recebidos e enviados;
    - `POST /friends/requests/{user_id}/accept`;
    - `DELETE /friends/requests/{user_id}`, para recusar ou cancelar;
    - `DELETE /friends/{user_id}`, para desfazer a amizade.
  - Regras:
    - pedir a si mesmo dá 422;
    - nome inexistente dá 404;
    - pedido repetido ou para quem já é amigo dá 409;
    - se B pede a A com um pedido de A para B pendente, os dois viram amigos.
  - O envio de pedidos entra no limite de frequência (`server/src/limit.rs`).
- **Hub:** entrega por usuário, para todas as conexões dele, sem inscrição.
  - `FRIEND_REQUEST`, `FRIEND_UPDATE` (aceito, recusado ou desfeito).
  - A presença de cada amigo: online quando a primeira conexão dele abre, offline quando a última
    fecha.
  - No `READY`, os amigos online.
- **Desktop:**
  - o primeiro item da barra de servidores (a coluna da esquerda) é "Amigos", acima dos
    servidores. Ele abre a tela de amigos:
    - online primeiro e em destaque, offline depois, apagados;
    - os pedidos recebidos, com aceitar e recusar, e os enviados, com cancelar;
    - "Adicionar amigo" pelo nome de usuário.
  - No menu do botão direito de um membro do servidor, "Adicionar amigo".
  - Usar os componentes aprovados dos diálogos (`modal`, `dialog_card`, `person`, `search_box`).

## Como conferir

- Integração (`server/tests/friends.rs`): o ciclo pedir, aceitar e desfazer; os 404, 409 e 422; o
  pedido cruzado vira amizade; a presença chega só aos amigos.
- Testes de unidade do hub: a entrega por usuário e a presença dos amigos.
- `scripts/teste-desktop-amigos.ps1` com duas contas.

## Comments
