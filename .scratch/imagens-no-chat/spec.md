# Envio de imagens nos canais de texto

Status: needs-triage
Prioridade: média (10) — muito pedida num chat, mas precisa antes do ADR de armazenamento
Depende de: um ADR de armazenamento de arquivos, sobre object storage (ver "Pontos de atenção"). O
pipeline de imagem segue a regra do avatar da spec de perfil: se o perfil vier antes, o módulo de
validação é reaproveitado; se não, nasce aqui e o perfil o reaproveita.

> **08/12/2026:** o servidor saiu do Render e roda no PC do dono, então a proposta de object storage
> abaixo está desatualizada. O ADR de armazenamento (issue 01 de `arquivos-no-chat`) decide para as
> duas specs, que passam a dividir a tabela `attachments` e as rotas.

## Objetivo

- **Enviar:** quem pode escrever num canal de texto também pode mandar imagens:
  - até **4 imagens por mensagem**, com ou sem texto;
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
  - um rate limit de envio por pessoa.
- **Segurança em primeiro lugar:** a regra é a do avatar: **o servidor nunca guarda nem entrega
  os bytes que recebeu.** Ele decodifica, valida e gera imagens novas, e só elas são guardadas e
  servidas. Isso vale mais aqui que no avatar, porque a imagem vem de qualquer membro e aparece
  no computador de todos do canal.

## Muda o que já existe

- **`Message` ganha `attachments`:** uma lista de anexos, com `serde(default)`. O client antigo
  ignora o campo e mostra só o texto.
- **`CreateMessageRequest` ganha `attachment_ids`:** com `serde(default)`, de 0 a 4 ids.
- **Texto vazio:** a mensagem pode ficar sem texto **se tiver ao menos uma imagem**. O
  `validate_message_content` passa a receber a quantidade de anexos. O teste `content_rules` é
  ajustado, não apagado.
- **Mensagens que expiram:** a mensagem expira em `message_ttl_days` (o `Hello` já manda esse
  valor), e os anexos dela são apagados junto, inclusive no object storage.
- **A web congelada** mostra "[imagem, abra no app]" no lugar de cada anexo. É uma linha no
  `MessagePane`, para quem usa a web não ver uma mensagem vazia.

## Como funciona

**Envio em duas etapas, como no Discord:**

1. **`POST /channels/{id}/attachments`:** o corpo é a imagem bruta, sem multipart.
   - O servidor valida e processa a imagem e devolve um `Attachment` com o `id`, a largura, a
     altura e o tamanho.
   - O anexo fica **pendente**: ligado a quem enviou e ao canal, mas a nenhuma mensagem ainda.
2. **`POST /channels/{id}/messages`** com `attachment_ids`. O servidor confere três coisas, na
   mesma transação do `INSERT` da mensagem:
   - cada anexo é da mesma pessoa e do mesmo canal;
   - nenhum anexo está ligado a outra mensagem;
   - todos ainda estão pendentes.
   
   Passando, liga os anexos à mensagem e difunde o `MESSAGE_CREATE` com eles.
3. **Faxina:** anexos pendentes há mais de 1 hora são apagados por uma tarefa periódica, a mesma
   que apaga as mensagens expiradas. Assim, uma imagem enviada sem mensagem não fica guardada
   para sempre.

Separar as etapas mantém a rota de mensagens com o limite de 64 KB (`MAX_BODY`), e o envio de uma
imagem grande não segura a mensagem.

**O client reduz antes de enviar:** a imagem com mais de 4096 px no lado maior é reduzida no app,
antes do envio. Isso poupa banda e trabalho do servidor. O servidor **não confia** nisso e aplica
todos os limites de novo.

## Segurança do arquivo

Cada etapa é obrigatória. Um arquivo que falhar em qualquer uma é recusado com `400` e um código de
erro próprio, e nada é gravado.

### 1. Recebimento

- **Corpo bruto com limite próprio de 8 MB,** só nessa rota. Acima disso, `413`, sem ler o resto.
- **Permissão antes de ler o corpo:**
  - a pessoa precisa ser membro do canal de texto e poder escrever nele;
  - quem está em timeout ou proibido de escrever no canal (governança) recebe `403` antes de o
    arquivo ser processado.
- **Rate limit:** 20 imagens a cada 10 minutos por pessoa, contando à parte do limite de
  mensagens.
- **Nome do arquivo:** o nome original nunca vira caminho nem decide o tipo. Ele é guardado só
  como texto de exibição, já tratado:
  - normalização NFC;
  - sem caracteres de controle e de direção (bidi);
  - sem `/`, `\` e `..`;
  - até 100 caracteres;
  - a extensão é trocada pela do formato gerado.

### 2. Identificação do formato pelos bytes

- **Só PNG, JPEG e WebP,** descobertos pela assinatura, nunca pelo `Content-Type` nem pela
  extensão.
- **Recusados antes de decodificar:**
  - SVG (é XML e pode levar script);
  - HTML, PDF, executáveis e ZIP;
  - GIF, BMP, TIFF, ICO, HEIC e AVIF;
  - qualquer outra coisa.

### 3. Decodificação com limites

- **Crate `image`,** só com os recursos `png`, `jpeg` e `webp`, todos em Rust.
- **Cabeçalho conferido antes de decodificar:** largura e altura entre 1 e 8192, e no máximo 16
  megapixels. Isso barra a bomba de descompressão, um arquivo pequeno que vira gigabytes de pixel.
- **`image::Limits`** com a memória máxima de uma imagem de 16 MP em RGBA (64 MB), para o caso de
  o cabeçalho mentir.
- **Isolado do resto:**
  - num `spawn_blocking`, com tempo máximo de 3 s;
  - no máximo **duas decodificações ao mesmo tempo** no processo, com um semáforo, porque o plano
    gratuito do Render tem 512 MB;
  - um pânico do decodificador, pego por `catch_unwind`, vira `400`.
- **WebP animado** é recusado (ver "Fora do escopo"). A animação só é aceita quando houver
  suporte.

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
- **Antivírus:** o que se guarda é só pixel re-codificado pelo próprio servidor, sem nenhum byte
  do arquivo enviado. Um antivírus (ClamAV) não acrescentaria proteção.

### 5. Entrega

- **Rotas:** `GET /attachments/{id}` e `GET /attachments/{id}/thumb`.
- **Acesso:**
  - só quem é membro do canal da mensagem, com Bearer;
  - os outros recebem `404`, e nunca `403`, para não confirmar que o anexo existe;
  - anexo pendente só é entregue a quem o enviou, para a prévia.
- **Cache:** o id é um UUID novo, então o cache pode ser longo e `immutable`.
- **Cabeçalhos fixos:**
  - `Content-Type`: `image/jpeg` ou `image/png`, conforme o que o servidor gerou;
  - `X-Content-Type-Options: nosniff`;
  - `Content-Security-Policy: default-src 'none'; sandbox`;
  - `Content-Disposition: inline`, com o nome tratado em `filename*`;
  - `Cross-Origin-Resource-Policy: same-site`.
  
  Mesmo aberta direto no navegador, nada executa.
- **Do object storage:** o servidor serve os bytes do object storage pela própria API. Assim,
  continua sendo ele quem decide o acesso. URLs assinadas direto no bucket ficam para quando a
  banda pesar, e entram no ADR.

### 6. No client (defesa dupla)

- **Decodificação com limites:** o desktop decodifica com o crate `image`, com os mesmos limites.
  Só mostra se o formato for o que o servidor diz e se o tamanho bater com o `Attachment`. Se
  algo falhar, aparece "imagem indisponível".
- **Cache local:** em `AppData\Local\Call\anexos\`, nomeado só pelo UUID, com caminho montado pelo
  app. O cache tem um teto (por exemplo, 500 MB) e apaga os mais antigos.
- **"Salvar imagem":**
  - abre o diálogo de salvar do sistema;
  - o nome sugerido é o nome tratado pelo servidor, tratado de novo no client;
  - a extensão é a do formato real.
  
  Nada é salvo sem a pessoa escolher onde.
- **Antes de enviar:** o client confere o formato e o tamanho e reduz a imagem, só para dar o
  erro mais cedo. Quem decide é o servidor.

## Escopo inicial

- **Banco:** uma migração com a tabela `attachments`:
  - `id`, `channel_id`, `uploader_id` e `message_id` (nulo enquanto pendente,
    `ON DELETE CASCADE`);
  - `filename`, `content_type`, `width`, `height`, `size` e `thumb_size`;
  - `storage_key` e `created_at`.
- **Armazenamento:** a imagem e a miniatura no object storage, conforme o ADR. Um trait pequeno
  no servidor (`Storage`), com uma versão em memória para os testes de integração.
- **Proto:**
  - `Attachment`;
  - `Message.attachments`;
  - `CreateMessageRequest.attachment_ids`;
  - as constantes de limite.
- **`api-client`:** `upload_attachment(channel, bytes)` e `attachment(id, thumb)`.
- **Desktop:**
  - o botão de anexar, que abre o diálogo de abrir arquivos;
  - arrastar para o chat (o `iced` entrega o evento de arquivo solto na janela);
  - as miniaturas no campo, com o "x";
  - o progresso do envio;
  - a imagem no histórico;
  - o visualizador e o "Salvar imagem".
- **Web:** a linha "[imagem, abra no app]".

## Fora do escopo

- **GIF e imagens animadas:** precisam de um widget que anime no `iced` e de limites próprios
  (quadros vezes pixels).
- **Colar imagem da área de transferência** (Ctrl+V). Pede um crate de clipboard com imagem,
  porque o do `iced` só tem texto. É a primeira a entrar depois.
- **Outros arquivos:** vídeo, áudio, PDF e documentos.
- **Imagens em mensagens privadas.** Entram quando a spec de mensagens privadas existir, pela
  mesma rota.
- **Prévia de links**, a imagem de um site colado no chat.
- **Editar a imagem antes de enviar:** cortar ou desenhar.
- **Marcar como sensível** (spoiler).
- **Detecção automática de conteúdo ilegal** (ver "Pontos de atenção").

## Pontos de atenção

- **Armazenamento (decisão antes de tudo):**
  - imagens de chat crescem sem parar; um canal ativo pode somar gigabytes;
  - o disco do Render free some a cada deploy;
  - o Postgres do plano gratuito tem pouco espaço, então `bytea` não serve aqui como serviu para
    o avatar.
  
  **Proposta para o ADR:** um object storage compatível com S3. O Cloudflare R2, por exemplo, tem
  uma faixa gratuita e não cobra pela saída de dados. Combinado com a expiração das mensagens, o
  espaço fica limitado. As specs de sons do servidor e de sons de entrada podem usar o mesmo
  armazenamento.
- **Memória do servidor:** duas decodificações de 16 MP ao mesmo tempo chegam a ~130 MB. Elas
  cabem nos 512 MB do Render, mas é a operação mais pesada do servidor. Medir no deploy. Se
  apertar, o semáforo cai para uma.
- **Conteúdo ilegal ou ofensivo:** a validação garante só que o arquivo é uma imagem segura, não
  o que ela mostra.
  - Nesta fase, a defesa é a moderação: o autor e o dono, ou um moderador com permissão, apagam
    a mensagem, e a imagem é apagada junto e some do object storage.
  - Hoje não existe apagar mensagem. Ele entra aqui, só para o autor e o dono, se a governança
    ainda não o tiver trazido.
  - Detecção automática de conteúdo ilegal (como as listas de hashes conhecidos) e um canal de
    denúncia precisam de uma **revisão jurídica** antes de o produto ser aberto a terceiros. Fica
    registrado como pendência, não como decisão desta spec.
- **Privacidade:** tirar o EXIF é obrigatório, não opcional. Uma foto com GPS mostraria a casa de
  quem enviou.
- **Banda:** o histórico baixa só miniaturas (algumas dezenas de KB cada). A imagem inteira só
  é baixada quando alguém abre.

## Plano de testes (obrigatório, sobretudo a segurança)

**Testes de integração do servidor (`server/tests/attachments.rs`), um por arquivo malicioso.**
Cada caso recebe `4xx` com o código certo, e nada é gravado (nem no `Storage` em memória):

- arquivos que não são imagem, mesmo com nome terminado em `.png`:
  - um executável (`MZ`);
  - um ZIP;
  - um HTML com `<script>`;
  - um PDF;
- formatos de imagem fora da lista:
  - um SVG com `<script>`;
  - um GIF;
  - um TIFF;
  - um HEIC;
  - um WebP animado;
- arquivos com tamanho ou dimensões inválidos:
  - um PNG de 50 KB que declara 30000×30000 (a bomba);
  - um PNG com 16.001 × 1.000 px, que passa de 16 MP;
  - um PNG de 0×0;
  - um JPEG truncado no meio;
  - 8 MB + 1 byte de corpo (`413`);
- um poliglota PNG + ZIP: é **aceito**, e a imagem guardada não contém o ZIP;
- um JPEG com GPS no EXIF: é aceito, e a imagem guardada não tem EXIF nenhum, conferido nos bytes;
- um JPEG com orientação 6 no EXIF: a imagem guardada sai em pé, com largura e altura trocadas.

**Regras de acesso e de vínculo:**

- quem não é membro do canal recebe `404` no envio e na entrega;
- quem está em timeout ou proibido de escrever no canal recebe `403` no envio;
- anexo de outra pessoa, de outro canal ou já usado em outra mensagem é recusado no
  `POST /messages`, e nada é gravado;
- mais de 4 anexos numa mensagem é recusado;
- uma mensagem sem texto e sem anexo continua recusada;
- uma mensagem só com imagem é aceita;
- o pendente com mais de 1 hora some na faxina;
- a mensagem expirada leva os anexos junto, e o `GET` passa a dar `404`;
- os cabeçalhos de segurança estão presentes em toda resposta de `GET /attachments/...`;
- o `MESSAGE_CREATE` leva os anexos (teste de WS).

**Unidade:**

- o tratamento do nome do arquivo (controle, bidi, `..`, barras e tamanho);
- a escolha de JPEG ou PNG conforme a transparência;
- o tamanho da miniatura;
- a decodificação com limites do client recusa os mesmos arquivos.

**Fuzzing:** um alvo do `cargo fuzz` para a validação do servidor, rodado ao menos 30 minutos
antes de liberar, sem pânico, travamento ou estouro de memória. O corpus guarda os arquivos de
teste acima.

**Medição:** a memória de pico do servidor ao receber 2 imagens de 16 MP ao mesmo tempo, anotada
na issue.

**Script `scripts/teste-desktop-imagens.ps1`, com duas contas:**

- a ana envia uma foto pelo botão e outra arrastando: a bia vê as duas em miniatura, e a foto
  abre inteira no visualizador;
- uma mensagem com 4 imagens e texto, e uma só com imagem;
- uma foto de celular deitada aparece em pé;
- "Salvar imagem" grava o arquivo onde a bia escolher;
- um `.exe` renomeado para `.png` e uma imagem de 10 MB dão as mensagens de formato e de tamanho;
- a web mostra "[imagem, abra no app]".

## Issues (a quebrar depois da triagem)

1. **ADR de armazenamento de arquivos:** object storage (qual), custos e o caminho de entrega.
   Também decide os sons das outras duas specs.
2. **Servidor, o pipeline de imagem:** o módulo isolado de validação e re-codificação, com os
   testes de arquivos maliciosos e o fuzzing, ainda sem rotas. Se o avatar da spec de perfil vier
   antes, reaproveita o dele.
3. **Servidor, rotas e vínculo:** a migração, o `Storage`, as duas etapas do envio, a entrega, a
   faxina dos pendentes, a expiração junto da mensagem e apagar mensagem, se ainda não existir.
4. **Desktop, ver:** a miniatura no histórico, o visualizador, o "Salvar imagem" e o cache. A web
   mostra a linha.
5. **Desktop, enviar:** o botão, arrastar, as miniaturas no campo, a redução antes do envio e o
   progresso.
