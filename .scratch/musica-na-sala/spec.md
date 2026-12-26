# Música na sala: um player para tocar junto

Status: ready-for-agent
Prioridade: média (46) [palpite] — pedido do Nilton em 26/12/2026
Depende de: nada. Usa a presença na voz, a mistura da chamada e o molde do quadro de áudios.

## Objetivo

Quem está numa sala de voz abre o painel **Música**, monta uma fila e toca para todos dali, como os
bots de música do Discord. A diferença é que os controles ficam numa tela, e não em comandos.

Exemplos:

- **Normal:** a Ana adiciona dez músicas do PC dela ao grupo e toca todas. O Beto, na mesma sala,
  ouve, abre o painel, pula uma e puxa a barra até o refrão.
- **Borda:** a Cris entra na sala no meio de uma música. Ela ouve do ponto em que os outros estão.
- **Falha:** a Ana escolhe um arquivo que não é áudio no meio dos dez. Os outros nove entram, e o
  painel diz qual falhou e por quê.

## Como funciona

**O servidor guarda o estado, e cada app toca a sua cópia.** É o caminho do quadro de áudios.

```
controle ─ POST .../music/player ─▶ servidor (fila e relógio) ─ MUSIC_UPDATE ─▶ cada app da sala
                                                                                │ baixa em pedaços
                                                                                ▼
                                                                     mistura da chamada
```

- **Não perde qualidade:** a música não passa pelo microfone, pelo RNNoise nem pelo codec da voz.
- **Cada um tem o seu volume,** e o som entra na referência do cancelamento de eco, como o resto.
- **O Nexus não muda,** e a música não disputa a banda da voz em tempo real.
- **O custo:** os apps ficam a alguns décimos de segundo uns dos outros. Entre casas diferentes não
  se percebe; dois PCs no mesmo cômodo, sim.

**Alternativa descartada:** um participante no servidor que publica o áudio no Nexus, como os bots do
Discord. Obriga o servidor a abrir arquivos de estranhos (o que o ADR 0002 evita), gasta CPU dele por
sala e tira o volume próprio.

## De onde vêm as músicas

| Fonte | Situação |
| --- | --- |
| Arquivos que os membros enviam (mp3, wav, ogg, opus, flac) | **Nesta entrega.** Viram a biblioteca do grupo |
| Audius (catálogo aberto de artistas independentes, com API grátis) | Reserva, se o YouTube não der certo |
| Rádios online, pelo Radio Browser (diretório aberto) | Reserva, se o YouTube não der certo |
| Jamendo | Só para uso não comercial, sem guardar cópia e com crédito. Fica de reserva |
| YouTube, no player oficial | **Escolhido pelo Nilton em 26/12/2026.** Protótipo em `youtube.md`. Tirar só o áudio os termos proíbem; foi o que fechou o Rythm em 2021 |
| Spotify, Deezer, Apple Music | Os termos proíbem tocar uma conta para várias pessoas. Fora |

Quem envia responde pelo direito de usar o arquivo. A biblioteca só aparece para os membros do grupo.

## Formato da faixa

O app de quem envia decodifica o arquivo e manda um formato só: **Opus estéreo de 48 kHz a
128 kbps constantes, em pacotes de 20 ms**. Cada pacote tem exatamente 320 bytes e começa por `0xFC`
(CELT, banda cheia, 20 ms, estéreo, um quadro). O arquivo é só a sequência de pacotes.

- O servidor confere sem decodificar: tamanho múltiplo de 320 e o primeiro byte de cada pacote. A
  duração sai do tamanho, e não do que o app diz.
- O pacote de tamanho fixo dispensa índice: o ponto `ms` da faixa fica no byte `ms / 20 * 320`.
- O app nivela o volume no envio, para uma música não gritar depois da outra.

## Regras

| Regra | Valor | Quem garante |
| --- | --- | --- |
| Faixas por grupo | 100 | Servidor, na transação do envio |
| Duração | de 1 s a 10 min (até 9,6 MB) | App avisa; servidor recusa |
| Espaço de todos os grupos somados | 5.000 MB, em `MAX_MUSIC_MB` | Servidor, na transação do envio |
| Título e artista | até 80 caracteres cada, numa linha | Servidor |
| Envios | 100 de uma vez, depois um por minuto, por pessoa | Servidor (`RateLimit`) |
| Tempo de cada envio | até 4 min | Servidor |
| Envios ao mesmo tempo no servidor | 3 | Servidor (semáforo; o contêiner tem 256 MB) |
| Quem envia | Qualquer membro, menos em timeout | Servidor (`access.rs`) |
| Quem apaga da biblioteca | Quem enviou, o dono e os moderadores com "Gerenciar os áudios" | Servidor |
| Quem controla o player | Quem está na sala, menos em timeout | Servidor (`VoiceStates`) |
| Itens na fila | 100 | Servidor |
| Comandos | 20 de uma vez, depois 2 por segundo | Servidor (`RateLimit`) |

Todos da sala controlam tudo, inclusive a fila dos outros. É o combinado entre amigos; cada item
mostra quem pediu.

## O player

Um por sala, em memória no servidor: a fila, o item atual, tocando ou pausado, a posição e o repetir.

| Comando | Efeito |
| --- | --- |
| Adicionar | Põe no fim da fila. Com o player parado, começa a tocar a primeira das novas |
| Tocar e pausar | Continua ou segura a posição, para todos |
| Parar | Encerra e esvazia a fila |
| Próxima e anterior | Muda de item, se o atual ainda é o que a pessoa via: dois cliques juntos não pulam duas. "Anterior" depois de 3 s volta ao começo da mesma música |
| Ir para um item, ir para um ponto | Clique na fila; barra de progresso |
| Tirar da fila | Se era o atual, segue o próximo |
| Embaralhar | Só o que ainda vai tocar |
| Repetir | A fila inteira, em volta |

- Cada música espera meio segundo para começar, o tempo de os apps baixarem o começo.
- Quem decide que a música acabou é o relógio do servidor. Assim a fila anda igual para todos.
- Acabou a fila sem repetir: o player some.
- A sala ficou vazia: ao fim da música atual, o player some. Quem caiu e voltou continua de onde está.
- O servidor reiniciou: as filas se perdem; a biblioteca não.
- Apagar uma faixa da biblioteca tira a faixa das filas.

## Contrato

```
GET    /guilds/{id}/music                         a biblioteca, em ordem alfabética
POST   /guilds/{id}/music?title=&artist=          envia uma faixa (corpo: os pacotes)
DELETE /guilds/{id}/music/{faixa}                 apaga
GET    /guilds/{id}/music/{faixa}?from=<pacote>   até 800 pacotes (16 s) a partir dali
POST   /guilds/{id}/music/player                  um comando, para a sala em que a pessoa está
```

Eventos novos, que apps antigos ignoram:

- `MUSIC_UPDATE {guild_id, channel_id, player}`: o estado inteiro do player, ou `null` quando some.
  Leva a posição em milissegundos, e não uma hora, porque o relógio de cada PC erra.
- `GUILD_MUSIC_UPDATE {guild_id}`: a biblioteca mudou.
- `SUBSCRIBED` ganha `music`: os players que já tocam. Serve a quem entra e a quem reconecta.

Tabela nova `music_tracks`. O **backup diário não leva o conteúdo dela**: seriam até 5 GB por dia, 11
vezes, e quem enviou tem o arquivo. Numa restauração a biblioteca volta vazia.

## No app

- Botão **Música** na chamada, ao lado do quadro de áudios. O painel fica no lugar do quadro.
- Em cima, o que toca: título, artista, barra de progresso, os controles e o seu volume.
- No meio, a fila, com quem pediu cada uma. Embaixo, a biblioteca, com busca e "Adicionar músicas".
- A faixa é baixada em pedaços de 16 s à frente da posição: começa rápido e não guarda tudo.
- Ficou mais de 300 ms fora do ponto do servidor: o app pula para o ponto certo.

Quem está sem som não ouve, como o resto da chamada.

## Fora desta entrega

- Playlists salvas com nome, para tocar uma lista inteira outro dia.
- Arquivos M4A (AAC), que o leitor do app ainda não abre.
- Audius e rádios, YouTube (`youtube.md`) e Spotify.
- Ouvir no Android, que por ora ignora os eventos, e na chamada privada.
- Renomear faixas, capa do álbum e votação para pular.

## Como conferir

- Testes: formato, player (todas as regras acima, com relógio de mentira), rotas e permissões,
  codificar e decodificar uma faixa, ressincronizar.
- Dois apps na mesma sala, com captura do som: os dois tocam, pausam e pulam juntos.
- **À mão, no Windows:** dois PCs com caixa de som, para ver se a música não volta como eco.

## O que já foi conferido

Em 26/12/2026, dois apps no Linux da nuvem, na mesma máquina, com a saída de cada um gravada: ouvem a
mesma música com até 31 ms de diferença, inclusive depois de pausar, pular, arrastar a barra e sair e
voltar no meio. Um arquivo quebrado entre cinco não impediu os outros. **Falta** o Windows, e dois PCs em
redes diferentes.

## Fontes

- Termos de desenvolvedor do Spotify, III.4: https://developer.spotify.com/policy
- Termos da API do YouTube, III.I: https://developers.google.com/youtube/terms/developer-policies
- Audius: https://docs.audius.co/ · Radio Browser: https://api.radio-browser.info/
- Opus, formato do primeiro byte: RFC 6716, seção 3.1
