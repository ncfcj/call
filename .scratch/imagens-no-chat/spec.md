# Envio de imagens nos canais de texto

Status: feito no servidor, no app do Windows (0.36.0) e no Android (0.5.0)

> **Como ficou (31/12/2026).** Esta seção vale mais que o resto do texto, que é a proposta de 09/12/2026.
>
> - **Onde fica:** no Postgres, como os sons e as músicas, e não no disco. Os motivos e a validação estão no
>   [ADR 0006](../../docs/adr/0006-imagens-das-mensagens-em-jpeg.md). As tabelas são `message_images` e
>   `message_image_files`, só de imagens: arquivos (33) terão prazo e regras próprios.
> - **Rotas:** `POST /channels/{id}/images`, `GET /images/{id}` e `GET /images/{id}/thumb`; a mensagem leva os
>   ids em `images`. Vale em canais, na conversa das salas e nas privadas.
> - **Limites:** 4 por mensagem. O app abre PNG, JPEG e WebP de até 32 MB e reduz até caber em 5 MB, 4096 px de
>   lado e 9 milhões de pixels. `MAX_IMAGES_MB` (5000) para todos, e um quinto disso por pessoa.
> - **Entrou a mais:** colar com Ctrl+V.
> - **Ficou de fora:** GIF animado, apagar mensagem (e a imagem com ela), nome do arquivo, cache em disco no app
>   e o fuzzing. O app web não existe mais.
> - **Android:** vê, abre com zoom, salva na galeria (`Pictures/Call`) e envia até 4, pelo seletor do sistema, que
>   não pede permissão. O Kotlin abre e reduz (`Attaching.kt`); o miolo guarda as escolhidas no celular até saírem
>   (`attached.rs`), e por isso o rascunho e a mensagem não enviada sobrevivem ao app fechar. De fora: tirar foto na
>   hora, colar pelo teclado e compartilhar de outro app. De um GIF vai só o primeiro quadro.
> - **Ordem de publicação:** o servidor antes dos apps. A migração só acrescenta tabelas.
>
> **Conferir no Windows** (a nuvem não alcança):
>
> 1. Arrastar uma e várias fotos do Explorer para a janela: o aviso aparece, e elas entram na bandeja.
> 2. Win+Shift+S e Ctrl+V no campo: o recorte entra na bandeja. Ctrl+V com texto continua colando texto.
> 3. O botão abre o seletor do Windows e aceita várias imagens.
> 4. Uma foto de celular tirada de lado aparece em pé.
> 5. Abrir a imagem, ampliar com a roda, arrastar, salvar e fechar com Esc.
> 6. Numa chamada, mandar 4 fotos grandes: a voz não pode picotar.
>
> **Conferir num celular** (os testes usam um Android simulado):
>
> 1. O botão abre o seletor do sistema, numera a ordem e para no que ainda cabe.
> 2. Uma foto da câmera em HDR, uma em HEIC, uma de 200 MP e uma tirada de lado: vão, em pé e com as cores certas.
> 3. Aproximar com dois dedos, arrastar, e passar para a imagem ao lado sem aumento.
> 4. Salvar: a imagem aparece na galeria, no álbum Call.
> 5. Escolher imagens, fechar o app e abrir de novo: elas seguem na bandeja.

Prioridade: média (10; importante, não urgente) — a mais pedida num chat; o ADR 0003 de armazenamento abre também os arquivos (33)
Depende de: o ADR 0003 de armazenamento de arquivos (issue 01 de `arquivos-no-chat`), que decide
para as duas specs. O pipeline de imagem segue a regra do avatar da spec `perfil`: se o perfil vier
antes, o módulo de validação é reaproveitado; se não, nasce aqui e o perfil o reaproveita.
Mexe com: `arquivos-no-chat` (mesma tabela `attachments`, mesmas rotas e a mesma faxina),
`server/src/retention.rs`, `server/src/config.rs`, `server/src/limit.rs`, `deploy/wsl/`.

> Reescrita em 09/12/2026. A versão anterior propunha um object storage na nuvem (Cloudflare R2),
> porque o disco do Render sumia a cada deploy. Isso não vale mais: o servidor roda no PC do
> Nilton, e os anexos ficam no disco de casa, como na spec `arquivos-no-chat`.
>
> Marcação: o que está como **[palpite]** é sugestão minha, sem confirmação do Nilton nem medição.
> Vale decidir na triagem.

## Objetivo

- **Enviar:** quem pode escrever num canal de texto também pode mandar imagens:
  - até **4 anexos por mensagem**, somando imagens e arquivos, com ou sem texto;
  - pelo botão de anexar ao lado do campo de mensagem, ou arrastando arquivos para o chat;
  - antes de enviar, as imagens aparecem como miniaturas no campo, cada uma com um "x" para
    tirar.
- **Ver:** no histórico, a imagem aparece em miniatura, com no máximo 400 px no lado maior. Um
  clique abre a imagem inteira num visualizador por cima do app, que fecha com Esc. No
  visualizador há "Salvar imagem".
- **Formatos:** PNG, JPEG e WebP estáticos. GIF e imagens animadas ficam para depois (ver "Fora
  do escopo").
- **Limites:**
  - **8 MB por imagem** no envio;
  - no máximo **16 megapixels** por imagem, por exemplo 4000×4000;
  - lados entre 1 e 8192 px;
  - o rate limit de anexos por pessoa (o mesmo da spec de arquivos).
- **Segurança em primeiro lugar:** a regra é a do avatar: **o servidor nunca guarda nem entrega
  os bytes que recebeu.** Ele decodifica, valida e gera imagens novas, e só elas são guardadas e
  servidas. Isso vale mais aqui que no avatar, porque a imagem vem de qualquer membro e aparece
  no computador de todos do canal.

É isso que separa uma imagem de um arquivo qualquer: o arquivo é guardado como veio e só pode ser
baixado; a imagem é refeita pelo servidor e pode ser mostrada dentro do app.

## Como é hoje (conferido no código em 09/12/2026)

- **Não existe** anexo, tabela de arquivos nem armazenamento de arquivos. O servidor não depende do
  crate `image`; o desktop usa o `iced` com `image-without-codecs` (só para os quadros da tela
  compartilhada, já em RGBA) e o `rfd` para os diálogos de arquivo.
- **Mensagens:** expiram em `MESSAGE_TTL_DAYS` (padrão 30), pelo expurgo de `server/src/retention.rs`
  a cada 6 h. O `Hello` manda `message_ttl_days`.
- **Mensagens privadas** são canais `kind = 'dm'` na mesma tabela `channels` (ADR 0001), com as
  mensagens na mesma tabela `messages`.
- **Apagar mensagem não existe.**
- **Corpo das rotas:** 64 KB (`MAX_BODY` em `server/src/routes/mod.rs`).
- **Rate limit** por pessoa em `server/src/limit.rs` (`Limits`), um campo por tipo de ação.

## Muda o que já existe

Tudo é dividido com a spec `arquivos-no-chat`. Quem vier primeiro cria a base; a outra só soma o
seu `kind`.

- **Tabela `attachments` única,** com `kind = 'image'` para as imagens desta spec (ver "Escopo
  inicial").
- **`Message` ganha `attachments`:** uma lista de anexos, com `serde(default)`. O client antigo
  ignora o campo e mostra só o texto.
- **`CreateMessageRequest` ganha `attachment_ids`:** com `serde(default)`, de 0 a 4 ids.
- **Texto vazio:** a mensagem pode ficar sem texto **se tiver ao menos um anexo**. O
  `validate_message_content` passa a receber a quantidade de anexos. O teste `content_rules` é
  ajustado, não apagado.
- **Mensagens privadas também [palpite]:** a versão anterior deixava as imagens em DM para depois,
  porque as DMs não existiam. Agora elas são canais como os outros, então a mesma rota serve sem
  trabalho a mais; a permissão é ser um dos dois da conversa.
- **A web** mostra "[imagem, abra no app]" no lugar de cada anexo de imagem, em
  `web/src/views/chat.rs`, para quem usa a web não ver uma mensagem vazia.

## O prazo das imagens

A spec de arquivos propõe `ATTACHMENT_TTL_DAYS` (padrão 7 dias **[palpite]**) para os arquivos, e
perguntou se as imagens seguem esse prazo ou o das mensagens. **Decidido pelo Nilton em 09/12/2026:**

- **A imagem dura o mesmo que a mensagem** (`MESSAGE_TTL_DAYS`, 30 dias). Ela faz parte da
  conversa: uma mensagem "olha isso" sem a foto perde o sentido.
- **O peso é pequeno,** porque o servidor re-codifica: uma foto de celular vira um JPEG de
  ~0,5 a 1,5 MB, mais uma miniatura de ~30 KB **[palpite, medir]**. Um grupo que mande 20 fotos
  por dia ocupa ~20 MB por dia, ~600 MB no prazo de 30 dias.
- **Na prática:** a faxina de anexos só vence os de `kind = 'file'`. A linha da imagem (e os
  bytes) somem quando a mensagem expira; a faxina apaga os bytes dos anexos cuja mensagem sumiu.
- **Cota:** as imagens contam na mesma cota do disco (`ATTACHMENT_MAX_GB`) e na cota por pessoa da
  spec de arquivos. Passando da cota, o envio recebe `507`.

## Como funciona

**Envio em duas etapas, como no Discord** (a mesma rota da spec de arquivos):

1. **`POST /channels/{id}/attachments`:** o corpo é o arquivo bruto, sem multipart, com o nome
   original no cabeçalho `X-Filename` (percent-encoded).
   - O servidor confere a permissão, o rate limit e a cota **antes** de ler o corpo.
   - Ele olha os primeiros bytes: se a assinatura for PNG, JPEG ou WebP, o anexo é tratado como
     imagem e passa pelo pipeline abaixo; senão, vira arquivo (quando a spec de arquivos existir)
     ou é recusado com `400` (enquanto só esta spec existir).
   - Uma imagem que tem a assinatura certa mas falha na validação é **recusada**, e não vira
     arquivo. Assim, ninguém contorna o pipeline mandando uma imagem quebrada de propósito.
   - Devolve um `Attachment` com o `id`, o `kind`, a largura, a altura e o tamanho.
   - O anexo fica **pendente**: ligado a quem enviou e ao canal, mas a nenhuma mensagem ainda.
2. **`POST /channels/{id}/messages`** com `attachment_ids`. O servidor confere três coisas, na
   mesma transação do `INSERT` da mensagem:
   - cada anexo é da mesma pessoa e do mesmo canal;
   - nenhum anexo está ligado a outra mensagem;
   - todos ainda estão pendentes.

   Passando, liga os anexos à mensagem e difunde o `MESSAGE_CREATE` com eles.
3. **Faxina:** a tarefa de hora em hora da spec de arquivos apaga os anexos pendentes há mais de
   1 hora. Assim, uma imagem enviada sem mensagem não fica guardada para sempre.

Separar as etapas mantém a rota de mensagens com o limite de 64 KB, e o envio de uma imagem grande
não segura a mensagem.

**O client reduz antes de enviar:** a imagem com mais de 4096 px no lado maior é reduzida no app,
antes do envio. Isso poupa a banda de casa e o trabalho do servidor. O servidor **não confia**
nisso e aplica todos os limites de novo.

## Segurança do arquivo

Cada etapa é obrigatória. Uma imagem que falhar em qualquer uma é recusada com `400` e um código de
erro próprio, e nada é gravado.

### 1. Recebimento

- **Limite próprio de 8 MB para imagem,** dentro do limite geral da rota (`ATTACHMENT_MAX_MB` da
  spec de arquivos). Acima disso, `413`, sem ler o resto.
- **Permissão antes de ler o corpo:**
  - a pessoa precisa ser membro do canal de texto (ou um dos dois da DM) e poder escrever nele;
  - quem está em timeout ou proibido de escrever no canal (governança) recebe `403` antes de o
    arquivo ser processado.
- **Rate limit:** 20 anexos a cada 10 minutos por pessoa, somando imagens e arquivos, num campo
  `attachment` novo em `Limits`, à parte do limite de mensagens.
- **Nome do arquivo:** o nome original nunca vira caminho nem decide o tipo. Ele é guardado só
  como texto de exibição, já tratado (a mesma função da spec de arquivos):
  - normalização NFC;
  - sem caracteres de controle e de direção (bidi);
  - sem `/`, `\` e `..`;
  - até 100 caracteres;
  - a extensão é trocada pela do formato gerado (`.jpg` ou `.png`).

### 2. Identificação do formato pelos bytes

- **Só PNG, JPEG e WebP,** descobertos pela assinatura, nunca pelo `Content-Type` nem pela
  extensão.
- **Recusados como imagem:** SVG (é XML e pode levar script), GIF, BMP, TIFF, ICO, HEIC e AVIF.
  Com a spec de arquivos, eles viram arquivo para baixar, nunca imagem mostrada no app.

### 3. Decodificação com limites

- **Crate `image`,** só com os recursos `png`, `jpeg` e `webp`, todos em Rust.
- **Cabeçalho conferido antes de decodificar:** largura e altura entre 1 e 8192, e no máximo 16
  megapixels. Isso barra a bomba de descompressão, um arquivo pequeno que vira gigabytes de pixel.
- **`image::Limits`** com a memória máxima de uma imagem de 16 MP em RGBA (64 MB), para o caso de
  o cabeçalho mentir.
- **Isolado do resto:**
  - o corpo inteiro (até 8 MB) fica na memória só para a imagem; os arquivos seguem em streaming
    para o disco;
  - num `spawn_blocking`, com tempo máximo de 3 s;
  - no máximo **duas decodificações ao mesmo tempo** no processo, com um semáforo, para um pico de
    envios não tirar memória da voz e do Postgres no mesmo WSL **[palpite]**;
  - um pânico do decodificador, pego por `catch_unwind`, vira `400`.
- **WebP animado** é recusado (ver "Fora do escopo").

### 4. Geração das imagens novas

- **Orientação aplicada:** a orientação do EXIF é aplicada nos pixels antes de jogar o EXIF fora.
  Assim, foto de celular não aparece deitada.
- **Re-codificação pelo servidor:**
  - imagem sem transparência vira **JPEG de qualidade 85**;
  - imagem com transparência vira **PNG**;
  - lado maior de até 4096 px.
- **Tudo o que não é pixel fica para trás:**
  - **EXIF, com o GPS de onde a foto foi tirada,** e o modelo do aparelho. É uma proteção de
    privacidade de quem envia, que muitas vezes nem sabe que a foto carrega isso;
  - XMP, IPTC, comentários e perfis ICC;
  - pedaços extras do formato e qualquer byte depois do fim da imagem.

  Um poliglota, um arquivo que é imagem e HTML, ZIP ou JAR ao mesmo tempo, sai só imagem.
- **Miniatura:** uma segunda imagem com no máximo 400 px no lado maior, no mesmo formato. É ela
  que o histórico baixa, e a imagem inteira só é baixada quando alguém abre.
- **`sha256`** da imagem gerada, na coluna da spec de arquivos, para o `ETag`.
- **Antivírus:** o que se guarda é só pixel re-codificado pelo próprio servidor, sem nenhum byte
  do arquivo enviado. Um antivírus (ClamAV) não acrescentaria proteção.

### 5. Entrega

- **Rotas:** `GET /attachments/{id}` (a mesma dos arquivos) e `GET /attachments/{id}/thumb` (só
  para imagens).
- **Acesso:**
  - só quem é membro do canal da mensagem, com Bearer;
  - os outros recebem `404`, e nunca `403`, para não confirmar que o anexo existe;
  - anexo pendente só é entregue a quem o enviou, para a prévia.
- **Cache:** o id é um UUID novo, então o cache pode ser longo e `immutable`.
- **Cabeçalhos fixos:**
  - `Content-Type`: `image/jpeg` ou `image/png`, conforme o que o servidor gerou (os arquivos
    usam sempre `application/octet-stream`);
  - `X-Content-Type-Options: nosniff`;
  - `Content-Security-Policy: default-src 'none'; sandbox`;
  - `Content-Disposition: inline`, com o nome tratado em `filename*`;
  - `Cross-Origin-Resource-Policy: same-site`.

  Mesmo aberta direto no navegador, nada executa.
- **Do disco de casa:** o servidor lê o arquivo do `Storage` e entrega pela própria API, então
  continua sendo ele quem decide o acesso. A banda sai pela internet de casa, pelo túnel do
  Cloudflare.

### 6. No client (defesa dupla)

- **Decodificação com limites:** o desktop decodifica com o crate `image`, com os mesmos limites,
  e entrega o RGBA ao `iced` (`image::Handle::from_rgba`), como já faz com os quadros da tela. Assim
  o `iced` continua sem codecs. Só mostra se o formato for o que o servidor diz e se o tamanho bater
  com o `Attachment`. Se algo falhar, aparece "imagem indisponível".
- **Decodificação fora da thread da interface,** numa `Task`, para uma conversa com muitas
  miniaturas não travar a rolagem.
- **Cache local:** em `AppData\Local\Call\anexos\`, nomeado só pelo UUID, com caminho montado pelo
  app. O cache tem um teto (por exemplo, 500 MB) e apaga os mais antigos.
- **"Salvar imagem":**
  - abre o diálogo de salvar do sistema (`rfd`, que o app já usa);
  - o nome sugerido é o nome tratado pelo servidor, tratado de novo no client;
  - a extensão é a do formato real.

  Nada é salvo sem a pessoa escolher onde.
- **Antes de enviar:** o client confere o formato e o tamanho e reduz a imagem, só para dar o
  erro mais cedo. Quem decide é o servidor.

## Escopo inicial

- **Banco:** a tabela `attachments` da spec de arquivos, se ainda não existir:
  - `id`, `kind` (`image` ou `file`), `channel_id`, `uploader_id` e `message_id` (nulo enquanto
    pendente, `ON DELETE CASCADE`);
  - `filename`, `content_type`, `size` e `sha256`;
  - desta spec: `width`, `height` e `thumb_size` (nulos para arquivo);
  - da spec de arquivos: `expires_at` e `expired_at`;
  - `storage_key` e `created_at`.
- **Armazenamento:** a imagem e a miniatura no disco de casa, conforme o ADR 0003, pelo trait
  `Storage` (em disco e em memória para os testes). A miniatura fica ao lado, com o sufixo
  `.thumb`.
- **Servidor:** o módulo do pipeline (validação e re-codificação), isolado e sem rotas, que o avatar
  da spec `perfil` também usa; a decisão imagem ou arquivo na rota de envio; a rota da miniatura.
- **Proto:**
  - `Attachment` com `kind`, `width`, `height` e `thumb_size`;
  - `Message.attachments`;
  - `CreateMessageRequest.attachment_ids`;
  - as constantes de limite.
- **`api-client`:** `upload_attachment(channel, bytes, nome)` com progresso, e `attachment(id,
  thumb)`.
- **Desktop:**
  - o botão de anexar, que abre o diálogo de abrir arquivos (`rfd`);
  - arrastar para o chat (o `iced` entrega o evento de arquivo solto na janela);
  - as miniaturas no campo, com o "x";
  - o progresso do envio;
  - a imagem no histórico, no canal e na DM;
  - o visualizador e o "Salvar imagem".
- **Web:** a linha "[imagem, abra no app]".

## Fora do escopo

- **GIF e imagens animadas:** precisam de um widget que anime no `iced` e de limites próprios
  (quadros vezes pixels). Com a spec de arquivos, um GIF pode ir como arquivo para baixar.
- **Colar imagem da área de transferência** (Ctrl+V). Pede um crate de clipboard com imagem,
  porque o do `iced` só tem texto. É a primeira a entrar depois.
- **Outros arquivos** (vídeo, áudio, PDF, documentos): ficam na spec `arquivos-no-chat`.
- **Prévia de links**, a imagem de um site colado no chat (spec `links-no-chat`).
- **Editar a imagem antes de enviar:** cortar ou desenhar.
- **Marcar como sensível** (spoiler).
- **Detecção automática de conteúdo ilegal** (ver "Pontos de atenção").

## Pontos de atenção

- **Armazenamento:** decidido no ADR 0003, junto da spec de arquivos (volume do Docker ou disco do
  Windows, backup e cota). As imagens não entram no backup diário do banco **[palpite]**, como os
  arquivos; depois de restaurar o banco, a mesma rotina marca como indisponíveis as imagens sem
  arquivo no disco, e o app mostra "imagem indisponível".
- **Memória do servidor:** duas decodificações de 16 MP ao mesmo tempo chegam a ~130 MB, mais os
  8 MB de cada corpo. É a operação mais pesada do servidor. Medir no PC de casa; se apertar a voz,
  o semáforo cai para uma.
- **Banda de casa:** o histórico baixa só miniaturas (algumas dezenas de KB cada), e a imagem
  inteira só quando alguém abre. Dez pessoas abrindo uma foto de 1 MB são 10 MB de upload.
- **Conteúdo ilegal ou ofensivo:** a validação garante só que o arquivo é uma imagem segura, não
  o que ela mostra, e agora ela fica no disco do Nilton.
  - Nesta fase, a defesa é a moderação: o autor e o dono, ou um moderador com permissão, apagam
    a mensagem, e a imagem é apagada junto e some do disco.
  - Hoje não existe apagar mensagem. Ele entra aqui, só para o autor e o dono, se a governança
    ainda não o tiver trazido.
  - Detecção automática de conteúdo ilegal (como as listas de hashes conhecidos) e um canal de
    denúncia precisam de uma **revisão jurídica** antes de o produto ser aberto a terceiros. Fica
    registrado como pendência, não como decisão desta spec.
- **Privacidade:** tirar o EXIF é obrigatório, não opcional. Uma foto com GPS mostraria a casa de
  quem enviou.

## Plano de testes (obrigatório, sobretudo a segurança)

**Testes de integração do servidor (`server/tests/attachments.rs`, o mesmo da spec de arquivos),
um por arquivo malicioso.** Cada caso com assinatura de imagem recebe `4xx` com o código certo, e
nada é gravado (nem no `Storage` em memória):

- arquivos que não são imagem, mesmo com nome terminado em `.png` (um executável `MZ`, um ZIP, um
  HTML com `<script>`, um PDF): **nunca** viram `kind = 'image'` nem são servidos como `image/*`.
  Sem a spec de arquivos, `400`; com ela, viram arquivo com `application/octet-stream`;
- formatos de imagem fora da lista (um SVG com `<script>`, um GIF, um TIFF, um HEIC, um WebP
  animado): o mesmo;
- arquivos com tamanho ou dimensões inválidos:
  - um PNG de 50 KB que declara 30000×30000 (a bomba);
  - um PNG com 16.001 × 1.000 px, que passa de 16 MP;
  - um PNG de 0×0;
  - um JPEG truncado no meio, que é recusado e **não** vira arquivo;
  - 8 MB + 1 byte de uma imagem (`413`);
- um poliglota PNG + ZIP: é **aceito**, e a imagem guardada não contém o ZIP;
- um JPEG com GPS no EXIF: é aceito, e a imagem guardada não tem EXIF nenhum, conferido nos bytes;
- um JPEG com orientação 6 no EXIF: a imagem guardada sai em pé, com largura e altura trocadas.

**Regras de acesso e de vínculo:**

- quem não é membro do canal recebe `404` no envio e na entrega;
- numa DM, só os dois da conversa enviam e veem;
- quem está em timeout ou proibido de escrever no canal recebe `403` no envio;
- anexo de outra pessoa, de outro canal ou já usado em outra mensagem é recusado no
  `POST /messages`, e nada é gravado;
- mais de 4 anexos numa mensagem é recusado;
- uma mensagem sem texto e sem anexo continua recusada;
- uma mensagem só com imagem é aceita;
- o pendente com mais de 1 hora some na faxina;
- passando da cota, `507`;
- com o relógio além de `ATTACHMENT_TTL_DAYS` e aquém de `MESSAGE_TTL_DAYS`, a imagem continua
  disponível;
- a mensagem expirada leva a imagem e a miniatura junto, no banco e no disco, e o `GET` passa a dar
  `404`;
- os cabeçalhos de segurança estão presentes em toda resposta de `GET /attachments/...`;
- o `MESSAGE_CREATE` leva os anexos (teste de WS).

**Unidade:**

- a escolha de JPEG ou PNG conforme a transparência;
- o tamanho da miniatura;
- a decodificação com limites do client recusa os mesmos arquivos.

**Fuzzing:** um alvo do `cargo fuzz` para o pipeline do servidor, rodado ao menos 30 minutos
antes de liberar, sem pânico, travamento ou estouro de memória. O corpus guarda os arquivos de
teste acima.

**Medição:** a memória de pico do servidor ao receber 2 imagens de 16 MP ao mesmo tempo, e o tamanho
médio de uma foto de celular depois da re-codificação, anotados na issue.

**Script `scripts/teste-desktop-imagens.ps1`, com duas contas:**

- a ana envia uma foto pelo botão e outra arrastando: a bia vê as duas em miniatura, e a foto
  abre inteira no visualizador;
- uma mensagem com 4 imagens e texto, e uma só com imagem;
- uma imagem numa DM entre as duas;
- uma foto de celular deitada aparece em pé;
- "Salvar imagem" grava o arquivo onde a bia escolher;
- um `.exe` renomeado para `.png` não aparece como imagem, e uma imagem de 10 MB dá a mensagem de
  tamanho;
- a web mostra "[imagem, abra no app]".

## Issues (a quebrar depois da triagem)

0. **ADR 0003 de armazenamento:** é a issue 01 de `arquivos-no-chat`, dividida com esta spec. O
   prazo das imagens já está decidido: o mesmo da mensagem.
1. **Servidor, o pipeline de imagem:** o módulo isolado de validação e re-codificação, com os
   testes de arquivos maliciosos e o fuzzing, ainda sem rotas. Se o avatar da spec `perfil` vier
   antes, reaproveita o dele.
2. **Servidor, as imagens nos anexos:** a base dos anexos (issue 02 de `arquivos-no-chat`), se
   ainda não existir; a decisão imagem ou arquivo no envio, a miniatura, a rota `/thumb` e a
   expiração junto da mensagem. Apagar mensagem, se ainda não existir.
3. **Desktop, ver:** a miniatura no histórico (canal e DM), o visualizador, o "Salvar imagem" e o
   cache. A web mostra a linha.
4. **Desktop, enviar:** o botão, arrastar, as miniaturas no campo, a redução antes do envio e o
   progresso. Divide o botão e o arrastar com a issue 03 de `arquivos-no-chat`.
