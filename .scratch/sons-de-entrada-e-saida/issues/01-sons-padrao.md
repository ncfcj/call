# Sons padrão de entrada e saída, no desktop

Status: ready-for-human
Prioridade: próxima (21)
Depende de: nada (a mixagem dos sons do servidor fica para quando eles existirem)

## O que fazer

- Dois sons padrão gerados no app (sem arquivo): duas notas de 0,15 s, Mi5 e Lá5. O de entrada
  sobe e o de saída desce.
- A decisão de "o que tocar" a partir do `VOICE_STATE_UPDATE` (`desktop/src/chime.rs`):
  - alguém entrou no meu canal, ou fui eu que entrei: entrada;
  - alguém saiu do meu canal, ou fui eu que saí: saída;
  - troca de canal: quem ficou no antigo ouve a saída, e quem está no novo ouve a entrada;
  - mudar só o mute ou o deaf não toca; o retrato do `SUBSCRIBED` não toca.
- No máximo um som por pessoa a cada 5 s (os seus não contam) e 3 sons ao mesmo tempo.
- Sem som (deaf), nada toca.
- Configurações > Áudio: "Sons de entrada e saída", com ligar e desligar, o volume e "Ouvir".
  Gravados em `voice_sounds` e `voice_sounds_volume`.

## Fora desta issue

- "Tocar só os sons padrão": só faz sentido com os sons pessoais (issues 2 e 3 da spec).
- A mixagem num buffer único da saída (sons do servidor, issue 1): cada som abre um stream curto
  do `cpal` na saída escolhida, e o Windows mistura com a chamada.

## Como conferir

- Testes de unidade em `desktop/src/chime.rs` e `desktop/src/settings.rs`.
- `scripts/teste-desktop-sons-de-entrada.ps1`.

## Comments
