# Envio de arquivos nos canais de texto

Status: needs-triage
Prioridade: média (33; importante, não urgente) — divide a tabela, as rotas e o ADR 0003 com o 10; sai logo depois dele, ou junto
Depende de: o ADR 0003 de armazenamento de arquivos (issue 01 abaixo). É o mesmo ADR que a spec
`imagens-no-chat` pede, agora com o servidor em casa.
Mexe com: `imagens-no-chat` (mesma tabela, mesmas rotas e a mesma faxina), `server/src/retention.rs`,
`server/src/config.rs`, `deploy/wsl/` (o volume dos arquivos e o backup).

> Marcação: o que está como **[palpite]** é sugestão minha, sem confirmação do Nilton nem medição.
> Vale decidir na triagem.

## Objetivo

Quem pode escrever num canal de texto também pode mandar **qualquer arquivo** (um PDF, um ZIP, um
`.txt`, um vídeo curto, um save de jogo), para os outros do canal baixarem. O arquivo **dura menos
que a mensagem**: depois do prazo dele, a mensagem continua no histórico, mas o anexo vira
"arquivo expirado".

O motivo do prazo menor: o servidor roda no PC do Nilton, com o disco dele. Mensagem de texto pesa
poucos KB; arquivo pesa MB. Sem um prazo curto, o disco enche com o tempo.

## Como é hoje (conferido no código em 08/12/2026)

- **Prazo das mensagens:** `MESSAGE_TTL_DAYS`, **padrão 30 dias**, entre 1 e 36.500
  (`server/src/config.rs`). Produção usa 30 (`deploy/wsl/call.env.example`). O `Hello` já manda o
  valor ao client (`message_ttl_days`).
- **Expurgo:** `server/src/retention.rs`, **a cada 6 h**, apaga em lotes de 1.000 as mensagens com
  UUIDv7 mais velho que o corte. O intervalo de 6 h foi escolhido para não acordar o Neon, que não
  existe mais.
- **Mensagens privadas** ficam na mesma tabela `messages` e expiram igual.
- **Corpo das rotas:** 64 KB (`MAX_BODY` em `server/src/routes/mod.rs`), também no WebSocket.
- **Não existe** anexo, tabela de arquivos nem armazenamento de arquivos. O banco mora no disco
  virtual do WSL; o backup diário (`deploy/wsl/backup.sh`) faz `pg_dump` para `/mnt/d/call-backups`.
- A entrada da internet é o túnel do Cloudflare (issue 05 de `servidor-em-casa`).

## O prazo dos arquivos

- **Nova variável `ATTACHMENT_TTL_DAYS`**, padrão **7 dias** **[palpite]**, entre 1 e
  `MESSAGE_TTL_DAYS`. Um valor maior que o das mensagens é recusado na subida, com mensagem clara
  (como já acontece com o `MESSAGE_TTL_DAYS` fora da faixa).
- **Conta a partir do envio do arquivo**, não do último download.
- **O `Hello` ganha `attachment_ttl_days`**, com `serde(default)`, para o app mostrar "expira em
  3 dias" no anexo e não oferecer o download de um arquivo vencido.
- **Vale para as imagens também [palpite]:** a spec `imagens-no-chat` dizia que os anexos expiram
  com a mensagem. Com o disco de casa, faz mais sentido um prazo só para todo anexo. Se o Nilton
  preferir imagens com o prazo das mensagens, basta a faxina olhar o tipo do anexo.
  **Decidido pelo Nilton em 09/12/2026:** a imagem dura o mesmo que a mensagem (30 dias), porque
  é re-codificada e pesa pouco. O prazo curto vale só para `kind = 'file'`.
- **Depois do prazo:**
  - os bytes somem do disco e a linha do anexo fica marcada `expired_at`, sem `storage_key`;
  - a mensagem continua, e o anexo aparece como "arquivo expirado" com o nome e o tamanho;
  - `GET /attachments/{id}` devolve `410 Gone`, para o app distinguir de "não existe";
  - quando a mensagem expira (30 dias), a linha do anexo vai junto (`ON DELETE CASCADE`).
- **Faxina a cada hora [palpite]**, separada do expurgo de mensagens de 6 h. O motivo das 6 h
  (o Neon) não vale mais, e a hora deixa o arquivo no máximo uma hora além do prazo. A mesma tarefa
  apaga os anexos pendentes há mais de 1 hora (como na spec de imagens).
- **Mensagem sem texto, só com anexo expirado:** continua no histórico, só com "arquivo expirado".

## O que muda no que já existe

Tudo o que a spec `imagens-no-chat` descreve para o vínculo vale aqui, numa estrutura só:

- **Tabela `attachments` única,** com uma coluna `kind`: `image` (processada pelo pipeline da spec
  de imagens) ou `file` (guardada como veio). Mais as colunas daqui: `sha256`, `expires_at` e
  `expired_at`.
- **`Message.attachments`** e **`CreateMessageRequest.attachment_ids`** como na spec de imagens.
  O `Attachment` do proto ganha `kind`, `expires_at` e `expired`.
- **Envio em duas etapas,** a mesma rota `POST /channels/{id}/attachments`. O servidor decide o
  `kind` pelos bytes: se for PNG, JPEG ou WebP válidos e a spec de imagens já existir, vira imagem;
  senão, arquivo.
- **Até 4 anexos por mensagem,** somando imagens e arquivos.
- **Texto vazio** permitido quando há ao menos um anexo (a regra da spec de imagens).
- **Web congelada:** "[arquivo, abra no app]" no lugar de cada anexo.

## Como funciona

1. **Enviar.** O app manda o arquivo bruto em `POST /channels/{id}/attachments`, com o nome original
   no cabeçalho `X-Filename` (percent-encoded). O servidor:
   - confere a permissão e o rate limit **antes** de ler o corpo;
   - grava em streaming num arquivo temporário no volume de anexos, calculando o SHA-256 no
     caminho e cortando com `413` ao passar do limite, sem segurar o arquivo na memória;
   - confere a cota do disco (abaixo);
   - move o temporário para o nome final (o UUID do anexo) e cria a linha pendente.
2. **Mandar a mensagem** com `attachment_ids`, conferido na mesma transação do `INSERT`, como na
   spec de imagens. O `MESSAGE_CREATE` leva os anexos.
3. **Baixar.** O app mostra o anexo como um cartão: ícone pelo tipo, nome, tamanho, "expira em N
   dias" e o botão "Baixar". Baixar abre o diálogo de salvar do sistema; nada abre sozinho.

## Limites

- **Tamanho por arquivo: 25 MB [palpite].** Abaixo dos 100 MB por requisição que o plano gratuito
  do Cloudflare aceita no túnel (conferir no plano em uso). Configurável em `ATTACHMENT_MAX_MB`.
- **Rate limit:** 20 anexos a cada 10 minutos por pessoa, somando imagens e arquivos, à parte do
  limite de mensagens (o mesmo número da spec de imagens).
- **Cota do disco:** `ATTACHMENT_MAX_GB`, padrão **20 GB [palpite]**. Passando da cota, o envio
  recebe `507` ("o servidor está sem espaço para arquivos") e nada é gravado. O app mostra a
  mensagem; os anexos já enviados continuam. Um aviso no log quando passar de 80%.
- **Cota por pessoa [palpite]:** no máximo 1 GB de anexos vivos por pessoa, para uma pessoa só não
  ocupar a cota inteira.
- **Nome do arquivo:** tratado como na spec de imagens (NFC, sem controle nem bidi, sem `/`, `\` e
  `..`, até 100 caracteres), só como texto de exibição. **A extensão original é mantida**, porque
  aqui não há re-codificação.

## Segurança

Diferente das imagens, o servidor **não pode** re-codificar um arquivo qualquer. Ele guarda os bytes
como vieram. Então a defesa é: nunca interpretar no servidor, nunca executar nem exibir no client.

### No servidor

- **Nunca abre o arquivo.** Não descompacta, não lê metadado, não gera prévia. Só grava, conta os
  bytes e calcula o hash.
- **Caminho no disco montado só pelo UUID** (`<volume>/ab/cd/<uuid>`), nunca pelo nome enviado.
- **Volume de anexos sem permissão de execução** (`noexec` no bind mount, se o disco permitir
  **[palpite]**) e fora da pasta do código.
- **Entrega (`GET /attachments/{id}`):**
  - só membros do canal, com Bearer; os outros recebem `404`;
  - pendente, só para quem enviou;
  - `Content-Type: application/octet-stream` **sempre**, qualquer que seja o arquivo;
  - `Content-Disposition: attachment`, com o nome tratado em `filename*`;
  - `X-Content-Type-Options: nosniff`, `Content-Security-Policy: default-src 'none'; sandbox` e
    `Cross-Origin-Resource-Policy: same-site`;
  - `ETag` com o SHA-256 e suporte a `Range`, para retomar um download cortado.
  
  Mesmo aberto num navegador, o arquivo só é baixado, nunca exibido.
- **Antivírus (ClamAV):** fica como ponto de atenção, não no escopo. Ele pede ~1 GB de RAM a mais no
  WSL e dá falsa segurança. A proteção real é o Windows de quem baixa (próximo item).

### No app

- **Baixar só pelo diálogo de salvar,** com o nome tratado de novo no app. Nada é salvo nem aberto
  sem a pessoa escolher.
- **Mark of the Web:** o app grava o `Zone.Identifier` (Zone 3, internet) no arquivo salvo. Assim o
  SmartScreen e o Office tratam o arquivo como vindo da internet, que é o que ele é.
- **Aviso para executáveis:** `.exe`, `.msi`, `.bat`, `.cmd`, `.ps1`, `.vbs`, `.js`, `.scr`, `.lnk`,
  `.jar` e afins mostram, antes de salvar, "este arquivo pode rodar programas no seu computador. Só
  baixe se confiar em quem enviou". Não bloqueia, porque trocar um instalador entre amigos é um uso
  legítimo **[palpite]**.
- **Conferência do hash:** o app confere o SHA-256 depois de baixar e apaga o arquivo se não bater.
- **Sem "abrir" no app.** Não há botão de abrir, só o de mostrar na pasta depois de salvar.

## Armazenamento (o que vai para o ADR 0003)

A spec de imagens propunha um object storage na nuvem (R2), porque o disco do Render sumia a cada
deploy. Isso mudou: o servidor roda no PC do Nilton, e não há nuvem. Proposta **[palpite]**:

- **Disco local, num volume do Docker** (`call_attachments`) montado no contêiner do servidor, ou
  num bind mount para um disco do Windows (`/mnt/d/call-anexos`), que sobrevive a uma reinstalação
  do WSL. O ADR decide entre os dois; o segundo é mais lento pelo 9P do WSL e precisa ser medido.
- **Um trait `Storage`** no servidor, com a versão em disco e a versão em memória para os testes.
  Trocar para um object storage depois é só outra implementação.
- **Backup:** os arquivos **não** entram no backup diário. Eles duram 7 dias, e o backup guarda
  semanas; perder os anexos de uma semana num desastre é aceitável **[palpite]**. Depois de
  restaurar o banco, uma rotina marca como expirados os anexos sem arquivo no disco.
- **Postgres não serve:** `bytea` funcionou para os sons (ADR 0002) porque são 144 KB; aqui são até
  25 MB, e o `pg_dump` diário ficaria enorme.

## Escopo inicial

- **ADR 0003:** onde guardar e como fazer backup (acima).
- **Servidor:**
  - a migração da tabela `attachments` (com `kind`), se a de imagens não tiver vindo antes;
  - o `Storage` em disco, com streaming e o hash;
  - as rotas de envio e de entrega, com os cabeçalhos e o `Range`;
  - `ATTACHMENT_TTL_DAYS`, `ATTACHMENT_MAX_MB` e `ATTACHMENT_MAX_GB` no `config.rs`, com a validação;
  - a faxina de hora em hora: pendentes, vencidos e o aviso de cota;
  - o `attachment_ttl_days` no `Hello`.
- **Proto e `api-client`:** os campos novos, `upload_attachment` com progresso e `download_attachment`
  com `Range`.
- **Desktop:**
  - o botão de anexar e arrastar para o chat (o mesmo da spec de imagens);
  - o cartão do arquivo no campo antes de enviar, com o "x" e o progresso;
  - o cartão no histórico, com "Baixar", o prazo e o estado "arquivo expirado";
  - o diálogo de salvar, a Mark of the Web, o aviso de executável e a conferência do hash.
- **Deploy:** o volume no `deploy/wsl/compose.yaml`, as variáveis no `call.env.example` e uma seção
  no `LEIA.md`.
- **Web:** a linha "[arquivo, abra no app]".

## Fora do escopo

- **Prévia** de PDF, vídeo, áudio ou texto dentro do app.
- **Mensagens privadas.** Entram depois pela mesma rota, como na spec de imagens.
- **Arquivos maiores que o limite** em partes (upload em pedaços).
- **Prazo escolhido por quem envia** ("apagar em 1 dia").
- **Fixar um arquivo** para ele não expirar.
- **Antivírus no servidor** e detecção de conteúdo ilegal (ver "Pontos de atenção").
- **Apagar o anexo antes do prazo** sem apagar a mensagem. Apagar a mensagem leva o anexo junto,
  quando apagar mensagem existir.

## Pontos de atenção

- **Disco e banda do PC de casa:** o upload de quem baixa sai pela internet de casa. Dez pessoas
  baixando 25 MB são 250 MB de upload. Medir na primeira semana.
- **Termos do Cloudflare:** o túnel gratuito não é feito para servir muitos arquivos grandes. Para
  um grupo de amigos deve ficar longe de qualquer limite, mas vale reler os termos antes de aumentar
  o `ATTACHMENT_MAX_MB` **[palpite]**.
- **Conteúdo ilegal:** o servidor guarda bytes de qualquer um no disco do Nilton. A defesa nesta
  fase é o prazo curto e a moderação (apagar a mensagem). O mesmo alerta jurídico da spec de imagens
  vale aqui, e mais forte, antes de abrir o servidor para desconhecidos.
- **Malware entre amigos:** o servidor não sabe se um `.exe` é vírus. Por isso o aviso, a Mark of the
  Web e nada de abrir sozinho.
- **Ordem com a spec de imagens:** as duas usam a mesma tabela e as mesmas rotas. Quem vier primeiro
  cria a base; a outra só soma o `kind`. Arquivos é mais simples no servidor (não há decodificação),
  então pode vir antes **[palpite]**.

## Plano de testes

**Integração do servidor (`server/tests/attachments.rs`):**

- envio e download de um arquivo de 1 MB: os bytes e o SHA-256 batem;
- 25 MB + 1 byte recebe `413`, e não sobra arquivo temporário no disco;
- passando da cota do servidor, `507`, e nada gravado; idem a cota por pessoa;
- quem não é membro recebe `404` no envio e no download; quem está em timeout, `403` no envio;
- `Content-Type: application/octet-stream` e `Content-Disposition: attachment` para um `.html`,
  um `.svg` e um `.exe`;
- um nome com `../`, barras, bidi e 300 caracteres é tratado, e o arquivo no disco fica só com o
  UUID;
- `Range` devolve `206` com o pedaço certo;
- com o relógio adiantado além de `ATTACHMENT_TTL_DAYS`, a faxina apaga os bytes, o `GET` dá `410`
  e a mensagem continua, com o anexo `expired`;
- com o relógio além de `MESSAGE_TTL_DAYS`, a linha do anexo some junto da mensagem;
- pendente há mais de 1 hora some na faxina;
- `ATTACHMENT_TTL_DAYS` maior que `MESSAGE_TTL_DAYS` impede a subida;
- o `MESSAGE_CREATE` e o `Hello` levam os campos novos (teste de WS).

**Unidade:** o tratamento do nome; a lista de extensões executáveis; o caminho no disco a partir do
UUID.

**Script `scripts/teste-desktop-arquivos.ps1`, com duas contas:**

- a ana envia um PDF pelo botão e um ZIP arrastando; a bia vê os cartões e baixa os dois;
- o arquivo salvo tem o `Zone.Identifier` (`Get-Content arquivo -Stream Zone.Identifier`);
- um `.exe` mostra o aviso antes de salvar;
- um arquivo de 30 MB dá a mensagem de tamanho;
- com `ATTACHMENT_TTL_DAYS=1` e a faxina forçada, o cartão vira "arquivo expirado".

## Issues (a quebrar depois da triagem)

1. **ADR 0003, armazenamento de arquivos no servidor de casa:** volume do Docker ou disco do
   Windows, backup e a cota. Substitui a proposta de object storage da spec de imagens.
2. **Servidor, a base dos anexos:** a tabela com `kind`, o `Storage` em disco, as duas etapas, a
   entrega com `Range`, o prazo, a cota e a faxina de hora em hora. Serve também para as imagens.
3. **Desktop, enviar e baixar:** o botão, arrastar, os cartões, o progresso, o diálogo de salvar, a
   Mark of the Web, o aviso de executável e o "arquivo expirado". A web mostra a linha.
4. **Deploy:** o volume, as variáveis e o `LEIA.md`.
