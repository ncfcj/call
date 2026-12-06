# Sons de entrada e saída: o padrão e o de cada pessoa

Status: ready-for-human
Prioridade: próxima (21)
Depende de: nada (a mixagem dos sons do servidor fica para quando eles existirem)

## O que fazer

- **Padrão:** dois sons gerados no app (sem arquivo), duas notas de 0,15 s, Mi5 e Lá5. O de
  entrada sobe e o de saída desce.
- **Quando tocar** (`desktop/src/chime.rs`), a partir do `VOICE_STATE_UPDATE`:
  - alguém entrou no meu canal, ou fui eu que entrei: entrada;
  - alguém saiu do meu canal, ou fui eu que saí: saída;
  - troca de canal: quem ficou no antigo ouve a saída, e quem está no novo ouve a entrada;
  - mudar só o mute ou o deaf não toca; o retrato do `SUBSCRIBED` não toca;
  - no máximo um som por pessoa a cada 5 s (os seus não contam) e 3 ao mesmo tempo;
  - sem som (deaf), nada toca. Sempre ligado, sem volume próprio.
- **Som de cada pessoa** (ADR 0002): em Configurações > Áudio, "Escolher arquivo" e "Usar o
  padrão" para a entrada e para a saída. O app decodifica, recusa mais de 3 s e envia PCM de
  16 bits, mono, 24 kHz. O servidor confere, normaliza o volume e guarda em `user_sounds`.
  - `VoiceState` leva `join_sound` e `leave_sound`, lidos do banco quando a pessoa entra na voz.
  - O app baixa os sons de quem está na voz antes de precisar; um som ainda não baixado toca
    quando chega, e o padrão se não chegar.
  - `GET /user-sounds/{id}` só para quem tem um servidor em comum com o dono.

## Fora desta issue

- "Tocar só os sons padrão" (pedido: o som fica sempre ligado).
- O app web (congelado) ignora os campos novos.

## Como conferir

- Unidade: `desktop/src/chime.rs`, `crates/proto/src/sound.rs`, `server/src/routes/sounds.rs` e
  `server/src/voice_state.rs`.
- Integração (CI): `server/tests/user_sounds.rs`.
- `scripts/teste-desktop-sons-de-entrada.ps1`.

## Comments

### 06/12/2026 — 2ª rodada

- Pedidos: o som próprio de cada pessoa, até 3 s, ouvido em qualquer servidor; sem o
  liga/desliga e sem o volume.
- A ana do script não aparece na lista da chamada porque entra só pelo WebSocket, sem áudio: a
  lista da chamada mostra o LiveKit. O som toca mesmo assim.

### 06/12/2026 — 3ª rodada

- O nome do arquivo aparece em Entrada e Saída (coluna `name`, migração própria, porque a dos
  sons já tinha rodado no banco local).
- A saída da ana "falhou" porque ela saiu menos de 5 s depois de entrar: o limite por pessoa
  ignorou. O script agora espera.
- Pedido junto: o balão ao lado de cada canal de voz abre o chat dele sem entrar na chamada.
