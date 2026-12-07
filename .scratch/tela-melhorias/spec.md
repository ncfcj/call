# Melhorias no compartilhamento de tela

Status: ready-for-agent (triada em 06/12/2026: issues 01 e 02)
Prioridade: média
Depende de: `compartilhamento-de-tela` 01 (v0.18.0)
Bloqueia: nada

## Objetivo

Três ajustes no compartilhamento de tela do desktop:

1. A transmissão nunca passa da resolução real da fonte.
2. Quem assiste escolhe a resolução que quer ver, só da do host para baixo, e o HUD mostra qual
   está vendo.
3. No diálogo de compartilhar, o nome de cada janela não invade a miniatura ao lado.

## 1. Transmissão limitada à resolução da fonte

**Hoje.** A qualidade escolhida (de 480p a 2160p, em `screen::QUALITIES`) define a resolução do
`NativeVideoSource` e o bitrate (`Quality::bitrate`, ~0,05 bit por pixel por quadro). A captura
reduz o quadro grande, mas o quadro pequeno não é aumentado. Uma janela de 2560x1440 em "2160p 60"
anuncia 3840x2160 e reserva o bitrate de 4K: o encoder recebe 1440p com uma meta de banda feita
para 4K. Os buffers e o bitrate seguem a qualidade, não a fonte.

**O que fazer.**

- Medir a fonte antes de publicar: o tamanho da tela, ou o da área da janela (no primeiro
  quadro capturado, ou pelo `GetWindowRect`/`DwmGetWindowAttribute`).
- A resolução publicada é a menor entre a da qualidade e a da fonte, mantendo a proporção da fonte
  e sempre par (a regra de `shrink` que já existe). O bitrate é calculado sobre essa resolução.
- Janela que muda de tamanho no ar: o quadro continua sendo reduzido se crescer acima do teto.
  Republicar a cada mudança fica fora; o teto é o da fonte no começo.
- O diálogo de qualidade mostra desligadas (ou esconde) as opções acima da fonte, com uma dica:
  "A sua tela é 1440p". A padrão passa a ser a maior que a fonte permite, no fps padrão.
- O log diz a fonte e o que foi publicado: `tela: fonte 2560x1440, compartilhando em 1440p 60`.

**Como conferir.**

- Teste de unidade: a resolução publicada para fontes de 4K, 1440p, 1080p, ultrawide (3440x1440) e
  janela pequena (800x600), em cada qualidade; o bitrate segue a resolução publicada.
- Funcional: compartilhar uma tela 1440p em "2160p" e ver no log e no HUD de quem assiste 1440p. O
  uso de banda do host (Gerenciador de Tarefas ou `chrome://webrtc-internals` no LiveKit) cai em
  relação à v0.18.

## 2. Quem assiste escolhe a resolução

**Hoje.** A transmissão sai em uma camada só (`simulcast: false`) e todos recebem a mesma.

**O que fazer.**

- **Host:** publicar com `simulcast: true` e as camadas em `simulcast_layers`, da resolução
  publicada para baixo (ver "O que o SDK faz", abaixo). O LiveKit manda a cada pessoa a camada que
  ela pede, e o host envia as camadas uma vez só ao servidor.
- **Quem assiste:** no HUD da tela assistida, um botão com a resolução atual (ex.: "1440p") que
  abre um menu com as camadas que o host publica, da maior para a menor. A escolha pede a camada
  pelo `RemoteTrackPublication::set_video_quality`, e o quadro recebido sai nela.

**O que o SDK faz (conferido no `livekit` 0.12.1, `src/room/options.rs` e
`src/room/publication/remote.rs`; o patch de `vendor/` não mexe nisso):**

- Simulcast de tela existe: `compute_video_encodings` trata `TrackSource::Screenshare` como
  qualquer vídeo quando `simulcast` está ligado.
- **No máximo três camadas** (baixa, média e a principal), e só quando cabem: com o lado maior a
  partir de 960 px, as três; de 480 a 959 px, duas; abaixo disso, uma.
- **A camada extra padrão da tela é ruim para assistir:** sem `simulcast_layers`, o SDK põe uma
  camada só, com metade da resolução e **3 quadros por segundo** (o preset dele prioriza a nitidez
  da principal). Por isso as camadas vão declaradas à mão, com fps de verdade. Proposta: a
  principal na resolução publicada; a média em metade da altura; a baixa em um quarto. As duas
  menores no fps da principal limitado a 30, com o bitrate pela mesma regra de `Quality::bitrate`.
  Exemplo, com host em 2160p 60: 2160p 60, 1080p 30 e 540p 30.
- **Quem assiste escolhe só entre `Low`, `Medium` e `High`** (`VideoQuality`), e não uma resolução
  qualquer. Então o menu mostra as camadas que existem (por exemplo "2160p", "1080p" e "540p"), não
  os degraus fixos 2160p, 1440p, 1080p, 720p e 480p. Para ter 1440p entre 2160p e 1080p, seria
  preciso trocar a média, e sempre ficam três no máximo.
- `set_video_quality` diz a maior camada aceita: com a banda curta, o servidor manda uma menor.
  Por isso o HUD mostra o tamanho do quadro que chega.
- Numa faixa sem simulcast, `set_video_quality` só registra um aviso no log e não faz nada. Quem
  assiste a um host com a versão antiga do app vê o menu desligado, só com a resolução de chegada.
- O SDK liga e desliga as camadas do host conforme a demanda dos assistentes
  (`local_video_track.rs`, "toggle simulcast encoding layers… based on subscriber demand"): uma
  camada que ninguém pede não é codificada. Conferir no teste se isso vale para a tela e quanto o
  host gasta de CPU com as três camadas ligadas.
- Opção "Automática" (o padrão): o LiveKit escolhe pela banda e pelo tamanho na tela (adaptive
  stream), como hoje.
- **HUD:** mostra sempre a resolução que chega de verdade, lida do quadro recebido (ex.:
  "Vendo em 720p · host em 1440p"), e não só a que foi pedida: com a banda curta, o LiveKit pode
  mandar uma camada mais baixa.
- A escolha vale para aquela transmissão. Fica fora guardar uma preferência entre chamadas.
- **RAM de quem assiste:** a conversão I420 → RGBA e a `image::Handle` passam a ser do tamanho da
  camada recebida. Hoje elas seguem o quadro que chega, então isso vem junto, sem código novo.

**Possíveis impossibilidades.** Escolher uma resolução qualquer, fora das três camadas, não dá
pelo SDK. A saída seria o host publicar mais faixas, o que custa banda e CPU do host; não fazer.

**Como conferir.**

- Teste de unidade: as opções do menu para cada resolução de host (nunca acima dela), e o texto do
  HUD.
- Funcional: o host compartilha em 1440p; quem assiste escolhe 720p e vê "Vendo em 720p" e a
  imagem mais leve; volta para 1440p; "Automática" com a janela pequena cai sozinha. Um terceiro
  assistindo em 1440p não muda quando o segundo baixa.

## 3. Nomes das janelas no diálogo de compartilhar

**Hoje.** Na aba Janelas do `share_dialog`, um título comprido passa por cima do da janela à
direita.

**O que fazer.** Cortar o título com "..." na largura da coluna, pelo mesmo `ellipsize` da lista
de amigos (`desktop/src/chat.rs`), com a medida do texto na fonte e no tamanho usados ali. O título
inteiro aparece numa dica ao passar o mouse, como na lista de amigos, se ela fizer isso. Vale também
para os nomes das telas.

**Como conferir.** Abrir o diálogo com uma janela de título longo (uma aba de navegador com página
de nome comprido) ao lado de outra: os nomes não se encostam, e a dica mostra o título inteiro.

## Fora do escopo

- Republicar quando a janela compartilhada muda de tamanho.
- Guardar a resolução escolhida por quem assiste entre transmissões.
- Codec (VP9/AV1/H.264) e qualquer mudança no servidor: o token já aceita `screen_share`, e as
  camadas são do LiveKit.

## Muda o que já existe

- A qualidade padrão e as opções do diálogo de qualidade passam a depender da fonte.
- O host passa a enviar simulcast: mais CPU no host, menos banda para quem assiste em resolução
  menor. Medir antes e depois (a regra da 4e: a CPU parada e a memória numa chamada).
- Versão: MINOR (a escolha de resolução é funcionalidade nova; a 1 e a 3 são ajustes).

## Plano de testes

- Unidade: as três listas acima (resolução publicada, opções do menu, corte do nome).
- Funcional: `scripts/teste-tela-resolucao.ps1`, com duas janelas do app (o host numa tela 1440p, se
  tiver; senão, uma janela de tamanho conhecido).
- Regressão: `scripts/teste-compartilhamento-de-tela.ps1`.
