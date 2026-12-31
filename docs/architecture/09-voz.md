# Voz, tela e câmera

A mídia não passa pelo call-server. O app desktop pede um token, abre a sinalização pelo server
(que só a repassa) e manda e recebe a mídia direto do **Nexus**, o nosso SFU (repositório
`ncfcj/nexus`). O LiveKit saiu do projeto em 12/2026.

```mermaid
sequenceDiagram
    participant D as App desktop
    participant A as call-server
    participant N as Nexus
    D->>A: POST /channels/{id}/voice/nexus-token (Bearer)
    A->>A: membro do canal? sala cheia (10)? assina o JWT com NEXUS_SEGREDO
    A-->>D: {url, token, expires_in}
    D->>A: WebSocket /nexus/rtc (sinalização, com o token)
    A->>N: repassa para NEXUS_INTERNO (ws://nexus:7890/rtc)
    D->>N: mídia (WebRTC, UDP 7892)
    N->>A: POST /nexus/avisos {Entrou | Saiu} (assinado)
```

## O token

| Campo | Valor | Para quê |
|---|---|---|
| `sub` (identidade) | id do usuário | O Nexus identifica a pessoa, e os avisos dizem quem entrou |
| `name` | nome exibido | Aparece para os outros na sala |
| `sala` | id do canal de voz (ou da conversa privada) | Uma sala por canal |
| `publicar` | sim | Voz, tela e câmera |
| validade | 5 min | Só precisa durar até entrar |

HS256 com o `NEXUS_SEGREDO` (32 caracteres ou mais), o mesmo que o Nexus confere. Configuração:
`NEXUS_URL` (a URL da sinalização que o app usa, no próprio server) e `NEXUS_SEGREDO`, juntos;
`NEXUS_INTERNO` troca para onde o server repassa. Sem as duas, a voz fica desligada e o
`nexus-token` responde 404.

## Quem está em cada canal

O estado vive em memória no servidor (`VoiceStates`, em `server/src/voice_state.rs`) e chega pelo
WebSocket do chat (`SUBSCRIBED` traz todos, e cada mudança vem como `VOICE_STATE_UPDATE`, com
`channel_id: null` na saída).

- **Os avisos do Nexus são a fonte da verdade** para entrar e sair (`POST /nexus/avisos`,
  assinados com HMAC-SHA256 do corpo no header `x-nexus-assinatura`). É por eles que sai da lista
  quem fechou o app ou perdeu a conexão. Cada entrada guarda o número da conexão no Nexus
  (`participante`), e a saída só vale para o mesmo número: quem entra por outra janela derruba a
  primeira, mas a saída da antiga não o tira da lista.
- **Conferência a cada 30 s:** o server pergunta ao Nexus quem está em cada sala
  (`POST /call` com `{"pedido": "presenca"}`, assinado) e corrige a lista com um aviso que se
  perdeu (o server reiniciou, a rede piscou). Também tira quem só o app declarou e o Nexus não
  confirma: 1 minuto depois de o app se desconectar ou, com ele conectado, depois de 11 minutos (o app
  tenta voltar para a sala por até 10). Quem está na sala do Nexus nunca sai por aqui.
- **O app** avisa pelo WebSocket o mute, o deaf, a ausência, a tela e a câmera, e o canal em que está, só
  depois de conectado. Esse aviso repõe o mapa quando o servidor reinicia.
- **Tempo da chamada:** cada estado leva `call_ms`, há quanto tempo a chamada do canal está em
  andamento, do primeiro que entrou ao último que saiu. É uma duração, para o relógio do PC não
  importar. Vazio por menos de 20 s, o canal continua a mesma chamada. Se o servidor reinicia, ele
  recomeça do zero, mas quem já estava na chamada mantém o seu contador. A chamada privada conta no
  próprio app, desde o `CALL_ACCEPTED`.
- **Ausente:** `away_ms`, há quanto tempo a pessoa está ausente, nos dois sentidos: o app conta, e o
  server soma o tempo que passa até alguém perguntar. Assim o contador sobrevive a um server que
  reinicia. O botão fecha o microfone, e o app manda também `muted`, para os apps antigos; a marca
  automática (`desktop/src/away.rs`: 10 minutos sem mouse, teclado e voz) só avisa.
- **Sala cheia:** com 10 pessoas na sala, o `nexus-token` responde 409.
- **Limite:** o mapa só funciona com uma instância do servidor.

## Tirar alguém da sala

Moderação (tirar da chamada, expulsar, castigo) e apagar o canal pedem ao Nexus
`POST /call` com `{"pedido": "remover", "sala", "identidade", "motivo", "quando"}`, assinado. O
pedido vale por 60 s (`quando`, em segundos desde 1970). O Nexus avisa o app (`Removido`, com o
motivo) e fecha a conexão; o app sai da chamada sem tentar voltar e mostra o motivo.

## Chamada privada

A sala da conversa privada só aceita os dois, e só com a chamada atendida. Quando a sala fica
vazia por 20 s (`EMPTY_ROOM_GRACE`), o server encerra a chamada (`CALL_ENDED`). Esvaziar por um
instante (alguém caiu e voltou) não encerra.

Uma voz por vez: quando a chamada é atendida, o server tira os dois de qualquer outra sala em que
estejam, em qualquer janela ou aparelho. O app em que a pessoa ligou ou atendeu já sai sozinho.

## Música na sala

A música não passa pelo Nexus. O server guarda a biblioteca (`music_tracks`) e o player de cada sala, em
memória (`server/src/music.rs`): a fila, o item atual e o ponto. Cada app baixa a faixa em pedaços de
16 s e a soma à mistura da chamada, no ponto que o server contou.

- **O ponto vai em milissegundos, e não numa hora,** porque o relógio de cada PC erra. O app conta a
  partir da chegada do `MUSIC_UPDATE` e, a mais de 300 ms do ponto, pula para ele.
- **O server só confere a forma do arquivo.** Quem envia já manda Opus de tamanho fixo por pacote
  (`crates/proto/src/music.rs`), então o ponto da música e o byte saem um do outro.
- **O fim de cada faixa é do server:** uma tarefa dorme até a próxima acabar e avança a fila. Numa sala
  vazia, o player acaba. Se o server reinicia, as filas se perdem.
- **Um item da fila pode ser um vídeo do YouTube** (`QueueItem::video`): o app o mostra no player oficial,
  com WebView2, dentro do painel Música (`desktop/src/youtube.rs`, ADR 0003), e conta a duração ao server. O som dele
  não passa pela mistura da chamada.

## No app desktop

- `desktop/src/voice.rs`: a chamada (quem está, quem fala, mute, deaf, a tela e a câmera).
- `desktop/src/nexus_voice.rs`: a sala do Nexus. Voz em Opus CELT de banda cheia a 128 kbps,
  com a cópia do quadro anterior a 64 kbps (~192 kbps por pessoa falando), microfone e saída
  pelo `cpal`, eco e ruído pelo `mic_cleaner.rs`.
- `desktop/src/music.rs`: prepara o arquivo (converte e nivela o volume) e toca a faixa do player.
- `desktop/src/capture.rs` e `screen.rs`: a tela pelo Windows Graphics Capture, convertida para
  NV12 e reduzida na GPU, e codificada em H.264 (`nexus-video`). Só a tela que você assiste
  desce: o app avisa o Nexus de qual é (`Assistir`).
- `desktop/src/loopback.rs`: o som que vai com a tela, pelo loopback de processo do WASAPI. De uma
  janela, só o do programa dela. Da tela inteira, o do computador todo menos o do próprio Call,
  para ninguém ouvir a própria voz de volta.
- `desktop/src/camera.rs`: a câmera pelo Media Foundation, na qualidade nativa.
- **A chamada não cai sozinha:** se a conexão com o Nexus cai sem você sair, o app entra de
  novo (de 0,5 s a 8 s entre as tentativas) e volta a transmitir a tela e a câmera. Só desiste
  depois de 10 minutos sem conseguir (a internet caiu de vez).
