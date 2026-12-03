# A chamada privada no servidor: tocar, atender e a sala de voz

Status: ready-for-agent
Prioridade: média (11)
Depende de: `mensagens-privadas` (a conversa privada e as amizades). ADR `docs/adr/0001`.

## O que fazer

- **Estado da chamada, em memória** (como o `VoiceStates`):
  - uma chamada por conversa privada: quem ligou, para quem, desde quando e a fase
    (tocando, em chamada);
  - uma pessoa só toca ou fala numa chamada privada por vez.
  - Um restart do servidor perde as chamadas em andamento, e isso é aceito no MVP.
- **Rotas, só entre amigos** (quem não é participante recebe 404, e quem não é mais amigo, 403):
  - `POST /dms/{channel}/call`: liga. Se a outra pessoa já estava ligando para você, as duas
    ligações viram uma só e a chamada é atendida.
  - `POST /dms/{channel}/call/accept`, `/decline` e `/end`. O `end` de quem ligou, antes de
    atender, é o cancelar.
  - O token da sala sai pela rota de voz de sempre, `POST /channels/{id}/voice/token`, que passa
    a aceitar o canal da conversa (a sala do LiveKit é o id da conversa), só para os dois e só com
    a chamada atendida.
- **Eventos novos do WebSocket**, por usuário, aos dois participantes:
  - `CALL_RING {channel_id, caller}`;
  - `CALL_ACCEPTED {channel_id}`;
  - `CALL_ENDED {channel_id, reason}`, com `reason` em `declined`, `cancelled`, `missed` ou
    `hung_up`.
  - Um client antigo descarta os três.
- **Sem resposta em 30 s**, a chamada acaba como `missed`.
- **Amigo offline:** dá para ligar. Se ele conectar o WebSocket dentro dos 30 s, recebe o
  `CALL_RING` da chamada que ainda está tocando.
- **Fim da chamada:**
  - quando um dos dois desliga (`/end`);
  - quando o webhook do LiveKit avisa que a sala da conversa esvaziou;
  - quando a amizade é desfeita.
  - O webhook de uma sala de conversa não vira `VOICE_STATE_UPDATE` de servidor.
- **No `core`, a máquina de estados da chamada**, pura e testada: tocando, em chamada e
  encerrada, as transições e o tempo limite. O servidor e o desktop usam a mesma.

## Como conferir

- `core`: cada transição e o tempo limite.
- Integração (`server/tests/calls.rs`):
  - ligar, atender e os dois recebem o token da sala;
  - um terceiro recebe 404, e um ex-amigo 403;
  - recusar e cancelar encerram para os dois;
  - as ligações cruzadas viram uma só;
  - sem resposta, a chamada acaba como `missed`;
  - quem conecta enquanto toca recebe o `CALL_RING`.
- WebSocket: os eventos chegam só aos dois.
- Regressão: `teste-voz-token.ps1`. A rota de token dos canais de servidor não muda.

## Comments
