# Perfil do usuário: sobre, avatar, estilo do nome e mini-perfil

Status: needs-triage
Prioridade: média (9; importante, não urgente) — avatar e sobre; reaproveita o pipeline seguro de imagem do 10 e sai junto do nome exibido
Depende de: nada
Bloqueia: nada. A `aparencia` (customização local) é independente; só a aba das Configurações é
compartilhada.
Vai junto de: `nome-exibido/spec.md` (o nome exibido editável e a troca do `@` e do login). As duas
usam o mesmo `PATCH /users/@me/profile` e o mesmo `USER_UPDATE`, e podem sair na mesma versão.

## Objetivo

Cada pessoa tem um perfil que os outros veem:

- **Sobre:** texto livre de até 250 caracteres.
- **Avatar:** imagem enviada pela própria pessoa, mostrada no lugar da bolinha cinza de hoje (na
  voz, na lista de membros e nas mensagens).
- **Estilo do nome:** fonte, cor e sublinhado do nome exibido (que a pessoa edita conforme a spec
  `nome-exibido`). Vale para todos que veem o
  nome, diferente da `aparencia`, que é só local.
- **Mini-perfil:** abre com o clique esquerdo no nome de alguém, na lista de membros do servidor
  e na lista de quem está num canal de voz. Mostra o avatar, o nome com o estilo, o `@username` e
  o sobre.

Edição numa aba nova "Perfil" das Configurações (engrenagem), com uma prévia do mini-perfil.

## Escopo inicial

- Desktop (o produto). Na web, congelada, só o mínimo para não quebrar: ela ignora os campos
  novos.
- **Servidor:**
  - colunas novas no usuário;
  - `PATCH /users/@me/profile` (sobre, estilo do nome e, da spec `nome-exibido`, o nome exibido);
  - `PUT /users/@me/avatar` e `DELETE /users/@me/avatar`;
  - `GET /avatars/{id}`, a imagem servida pelo próprio servidor;
  - evento `USER_UPDATE` no WebSocket para os servidores em comum.
- **Proto:** `User` ganha `about`, `avatar` (id da versão, ou nulo) e `name_style`.
- **Mini-perfil:** um cartão sobre a tela, perto do clique, que fecha com um clique fora ou Esc.
  O clique direito na voz continua abrindo o volume.

## Fora do escopo

- Banner, status personalizado e pronomes.
- Avatar animado (GIF ou APNG). Só o primeiro quadro é aproveitado.
- Avatar por servidor.
- Moderação do conteúdo da imagem.
- Ver o perfil de quem não está em nenhum servidor em comum.

## Estilo do nome (visível para os outros)

- `font`: um de uma lista fixa de fontes embutidas no app (por exemplo: padrão, serifada,
  monoespaçada, arredondada). Nunca o nome de uma fonte qualquer do sistema: o servidor guarda
  só o identificador da lista e recusa o resto. Assim o nome aparece igual para todos.
- `color`: `#rrggbb`. O servidor valida com uma regex exata. Contraste: o app escurece ou clareia
  uma cor que some no fundo (contraste mínimo de 3:1 com o fundo do tema de quem vê). Assim ninguém
  fica com o nome invisível, nem o esconde de propósito.
- `underline`: sim ou não.
- **Guardado como colunas, não como JSON livre:** `name_font`, `name_color`, `name_underline`,
  com `CHECK` no banco.

## Sobre

- Até 250 caracteres, contados em `char` (Unicode). Valida no client e no servidor, com o mesmo
  `CHECK` no banco.
- Quebras de linha permitidas, no máximo 5. Os caracteres de controle e os de direção bidi
  (`U+202A`–`U+202E`, `U+2066`–`U+2069`) são removidos, para ninguém inverter o texto ao redor.
- **Sempre texto puro:**
  - no desktop, o `text` do iced não interpreta nada;
  - na web, se um dia mostrar, sem `inner_html` (o Leptos escapa por padrão).
  
  Links não viram clicáveis nesta fase.

## Avatar: segurança em primeiro lugar

A imagem vem de qualquer pessoa e é mostrada a todos os membros dos servidores em comum, então é
o ponto mais exposto desta feature. A regra é: **o servidor nunca guarda nem devolve os bytes que
recebeu.** Ele decodifica, valida, gera uma imagem nova e só ela é guardada e servida.

**Recebimento (`PUT /users/@me/avatar`):**
- Corpo bruto, sem multipart, com limite próprio de 2 MB (as outras rotas seguem com os 64 KB do
  `MAX_BODY`). Além disso, um rate limit por usuário (por exemplo, 5 trocas por hora).
- O tipo é descoberto pelos bytes (assinatura do formato), nunca pelo `Content-Type` nem por um
  nome de arquivo. Só PNG, JPEG e WebP. SVG é recusado sempre, porque é XML e pode levar script.
  GIF, BMP, TIFF, ICO, HEIC, AVIF e qualquer outro também são recusados.
- **Antes de decodificar,** o servidor lê só o cabeçalho e recusa largura ou altura acima de
  4096 px. Isso evita a bomba de descompressão, um arquivo pequeno que vira gigabytes na memória.
  O decodificador roda com limite de memória (`image::Limits`) e num `spawn_blocking`, com tempo
  máximo.

**Processamento:**
- Decodifica e recorta no centro, quadrado. Redimensiona para 256×256 e re-codifica como PNG ou
  WebP sem metadados.
- A re-codificação joga fora tudo o que não é pixel:
  - os metadados (EXIF, com GPS inclusive, XMP e comentários);
  - perfis ICC;
  - os pedaços extras do formato;
  - qualquer coisa depois do fim da imagem.
  
  Um arquivo que é imagem e HTML ao mesmo tempo (poliglota) sai só imagem.
- Guardado no Postgres (`bytea`, uns 30 a 80 KB por usuário), numa tabela própria, com um id novo
  a cada troca. O disco do Render free some a cada deploy, por isso não serve. Um object storage
  fica para quando o volume pedir.

**Entrega (`GET /avatars/{id}`):**
- O id é um UUID novo por versão. Pode ter cache longo (`immutable`), e trocar o avatar muda o
  endereço.
- Cabeçalhos fixos, sempre:
  - `Content-Type: image/png` ou `image/webp`, conforme o que o servidor gerou;
  - `X-Content-Type-Options: nosniff`;
  - `Content-Security-Policy: default-src 'none'; sandbox`;
  - `Content-Disposition: inline; filename="avatar.png"`;
  - `Cross-Origin-Resource-Policy: same-site`.
  
  Mesmo aberto direto no navegador, nada executa.
- **Acesso:** o avatar só é entregue a quem tem um servidor em comum com o dono. Como imagem não
  manda Bearer, o client baixa pela API autenticada e guarda em cache local, em vez de pôr a URL
  num `<img>` público. A decisão final vai num ADR.

**No app desktop:**
- O client também decodifica com o crate `image`, com limites, e mostra só se a imagem for
  quadrada, tiver até 256 px e vier num formato aceito. Se algo falhar, volta à bolinha.
- **Defesa dupla:** o client não confia que o servidor validou.

## Plano de testes (obrigatório, sobretudo o do avatar)

**Testes de integração do servidor, em `server/tests/`, um por caso.** Cada caso responde 4xx com
o código de erro certo, e nada é gravado:

- SVG com `<script>`;
- SVG com `onload`;
- SVG disfarçado com `Content-Type: image/png`;
- HTML puro (`<html><script>`) com `Content-Type: image/png`;
- poliglota GIF+JS (`GIF89a/*...*/=alert(1)`);
- PNG com HTML ou JS anexado depois do `IEND`;
- JPEG com HTML num comentário ou num campo EXIF. Este caso é aceito, mas o resultado não contém
  nenhum byte do HTML;
- arquivo truncado e arquivo vazio;
- bytes aleatórios;
- PNG de 1×1 declarado com 100000×100000 no cabeçalho (bomba de descompressão);
- imagem de 5000×10 (acima do limite de lado);
- corpo acima de 2 MB;
- GIF, BMP, TIFF e ICO válidos (formatos não aceitos);
- troca sem login (401) e o rate limit (429).

**Testes do resultado aceito:**
- A saída tem 256×256, `Content-Type` igual ao formato real e nenhum metadado: sem EXIF e sem GPS.
- A saída não contém nenhuma sequência de bytes da entrada além dos pixels. O teste procura a
  string do HTML e do script injetados.
- Os cabeçalhos de segurança estão presentes em toda resposta de `GET /avatars/{id}`, de sucesso
  e de erro.

**Acesso:**
- Quem não tem servidor em comum recebe 404 no avatar e no perfil.
- O avatar antigo some, com 404, depois da troca e depois do `DELETE`.

**Fuzzing:**
- Um alvo do `cargo-fuzz` na função de validação e re-codificação, com corpus de imagens válidas
  e quebradas.
- O alvo não pode dar pânico nem passar do limite de memória.
- Entra junto com a linha "Fuzzing" da tabela de qualidade do plano.

**Sobre:**
- 250 caracteres aceitos e 251 recusados, contados em emoji e acentos (não em bytes);
- os caracteres bidi e de controle são removidos;
- um texto com `<script>` e `<img onerror>` volta igual, como texto, sem virar HTML;
- mais de 5 quebras de linha são recusadas.

**Estilo do nome:**
- uma fonte fora da lista é recusada;
- cores `red`, `#fff`, `#12345g` e `#1234567` são recusadas;
- o `USER_UPDATE` chega aos servidores em comum e não chega aos outros.

**Desktop:**
- teste de unidade do decodificador do client com os mesmos arquivos maliciosos: nenhum é
  mostrado e o app não trava;
- teste de unidade do ajuste de contraste da cor do nome.

**Script de `scripts/`:**
- envia os arquivos maliciosos pela API real e confere as recusas e os cabeçalhos;
- no app, confere o mini-perfil na lista de membros e na voz, e o estilo do nome visto por outra
  conta.

## Pontos de atenção

- **Fontes do nome:**
  - têm de ir embutidas no app, para todos verem igual;
  - cada uma pesa no instalador, então são poucas e com licença livre (OFL);
  - a lista vive no `proto`, para o servidor e o client concordarem.
- **Dependência nova:** o crate `image` no servidor, só com os formatos PNG, JPEG e WebP ligados.
  Passa pelo `cargo deny` (licença e alertas), e o resto dos formatos fica desligado de propósito.
- **WebSocket:** o `USER_UPDATE` leva o perfil sem o avatar; o client baixa o avatar pelo id novo.
- **Web congelada:** a web continua mostrando a bolinha e o nome sem estilo. Isso fica anotado como
  diferença conhecida.
- **Conteúdo impróprio:** não há moderação de imagem nesta fase. Se for preciso, o dono do
  servidor poderá remover o avatar de alguém. Anotado para depois.

## Issues (a quebrar depois da triagem)

1. Servidor: colunas e `PATCH /users/@me/profile` (sobre e estilo do nome), `USER_UPDATE`, com os
   testes do sobre e do estilo. Divide a rota e o evento com a issue 1 do `nome-exibido`.
2. Servidor: o pipeline do avatar (validação, re-codificação, guarda e entrega), com todos os
   testes de segurança, mais o alvo de fuzzing e o ADR do acesso.
3. Desktop: a aba Perfil nas Configurações, com prévia, envio do avatar e edição do sobre e do
   estilo.
4. Desktop: o mini-perfil no clique esquerdo (membros e voz), o avatar no lugar da bolinha e o
   nome com estilo em todo lugar.
