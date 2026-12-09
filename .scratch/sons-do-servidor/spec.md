# Sons do servidor: uma mesa de sons tocada na chamada

Status: needs-triage
Prioridade: baixa (20; nem urgente nem importante) — diversão; mexe na mixagem local e no pipeline de arquivo
Depende de: governança 01 (cargos), para decidir quem gerencia os sons. Reaproveita o pipeline
seguro do avatar (spec de perfil) como modelo. A mixagem local usa o mesmo ponto do `AdmProxy` da
spec de clipes de áudio.

## Objetivo

Cada servidor tem uma **mesa de sons**: áudios curtos enviados pelo dono e pelos moderadores. Quem
está num canal de voz toca um som, e todos no mesmo canal o ouvem, como na mesa de sons do Discord.

- **Limites por servidor:**
  - até **8 sons**;
  - cada um com no máximo **5 segundos**;
  - envio de no máximo **512 KB**.
  
  Os três ficam em constantes no servidor, num lugar só.
- **Tocar:** um botão na barra da chamada abre a mesa, com a grade dos sons do servidor. Um clique
  toca o som para todos no canal.
- **Ouvir:** cada pessoa controla a própria experiência nas Configurações, na aba Áudio:
  - "Sons do servidor" fica ligado por padrão, e pode ser desligado;
  - um volume próprio para a mesa;
  - quem está sem som (deaf) não ouve a mesa.
- **Segurança em primeiro lugar:** o arquivo vem de qualquer moderador e toca no computador de
  todos. A regra é a do avatar: **o servidor nunca guarda nem entrega os bytes que recebeu.** Ele
  decodifica, valida e gera um áudio novo, e só esse áudio é guardado e servido. Ver a seção
  "Segurança do arquivo".

## Como o som chega aos outros

Pelo **evento, sem passar o áudio pela chamada.** Quem toca não manda áudio pelo LiveKit. O
servidor confere a permissão e difunde um evento `SOUND_PLAY` pelo WebSocket. Cada client no canal
toca o som localmente, a partir de uma cópia em cache. O Discord faz igual: o efeito de voz é um
evento, e cada client toca sozinho.

Esse jeito foi escolhido por quatro motivos:

- **Qualidade:** se o som entrasse no microfone, o processamento do WebRTC (supressão de ruído e
  cancelamento de eco) o destruiria. Também furaria o mudo e misturaria o som com a voz.
- **Controle de quem ouve:** cada pessoa aplica o próprio volume e pode desligar a mesa.
- **Sem segunda faixa:** publicar outra faixa de áudio no LiveKit pede um `NativeAudioSource` ao
  lado do áudio da plataforma, e não sabemos se convivem bem.
- **Peso:** o servidor só valida e difunde um evento. Não roda áudio nenhum.

**O custo:** cada client baixa cada som uma vez, até 480 KB. Os clients também podem tocar o som
com alguns milissegundos de diferença entre si, o que é aceitável para um efeito.

**Mixagem no client:** o som entra na saída que vai para o fone. O ponto é o `NeedMorePlayData` do
`GatedTransport` (`vendor/webrtc-sys`), por um buffer circular sem trava. É o mesmo ponto que a
spec de clipes usa para ler, aqui para escrever. Os clipes, se existirem, gravam o som da mesa
também.

## Escopo inicial

- **Banco:** uma migração com a tabela `guild_sounds`:
  - `id` (UUID novo a cada versão), `guild_id` e `name` (2 a 32 caracteres);
  - `emoji`, opcional, um só;
  - `pcm` (`bytea`, gerado pelo servidor);
  - `duration_ms`, `created_by` e `created_at`.
  
  O limite de 8 é conferido na mesma transação do `INSERT`, com o servidor travado
  (`SELECT ... FOR UPDATE` na linha do servidor). Assim, dois envios simultâneos não passam de 8.
- **Permissão:** o dono gerencia os sons. Moderadores gerenciam se o dono ligar um quinto
  interruptor, `mods_can_manage_sounds`, desligado por padrão como os outros da governança.
  - Entra no `Action` do `access.rs` e no registro de moderação.
  - Membros só tocam.
- **Rotas:**
  - `GET /guilds/{id}/sounds`: a lista, sem o áudio;
  - `POST /guilds/{id}/sounds?name=...&emoji=...`: o corpo é o arquivo bruto, sem multipart;
  - `PATCH /guilds/{id}/sounds/{sound}`: renomeia ou troca o emoji, sem trocar o áudio;
  - `DELETE /guilds/{id}/sounds/{sound}`;
  - `GET /sounds/{sound}`: o áudio gerado pelo servidor, só para membros do servidor;
  - `POST /guilds/{id}/sounds/{sound}/play`: toca no canal de voz em que a pessoa está.
- **Tocar, no servidor:**
  - a pessoa precisa estar num canal de voz desse servidor, segundo o `VoiceStates`;
  - não pode estar em timeout (governança), nem sem som;
  - **intervalo por pessoa:** um som a cada 3 s, para não virar spam. Fica num mapa em memória,
    como o `RateLimit`;
  - passando nas três regras, o evento `SOUND_PLAY {guild_id, channel_id, sound_id, user_id}` vai
    para o servidor. Só os clients naquele canal tocam.
- **Eventos:** `GUILD_SOUNDS_UPDATE {guild_id, sounds}` quando a lista muda. A web, congelada,
  ignora os eventos novos, porque client antigo já ignora evento desconhecido.
- **Desktop:**
  - a mesa na barra da chamada;
  - a aba "Sons" nas configurações do servidor (para quem gerencia): enviar, renomear, apagar e
    ouvir antes de enviar;
  - o cache em `AppData\Local\Call\sons\{id}.wav`;
  - a mixagem local;
  - o nome de quem tocou aparece por um instante ao lado do nome na lista da voz.

## Segurança do arquivo

Cada etapa abaixo é obrigatória. Um arquivo que falhar em qualquer uma é recusado com `400` e um
código de erro próprio, e nada é gravado.

### 1. Recebimento

- **Corpo bruto com limite próprio de 512 KB** (`DefaultBodyLimit` só nessa rota; as outras
  seguem com os 64 KB do `MAX_BODY`). Acima disso, `413`, sem ler o resto.
- **Rate limit de envio:** 10 envios por hora por pessoa, e 30 por servidor.
- **Permissão conferida antes de ler o corpo:** quem não pode gerenciar recebe `403` sem que o
  arquivo seja processado.
- **Nome e emoji validados como texto de usuário:**
  - normalização Unicode (NFC);
  - sem caracteres de controle nem de direção (bidi);
  - entre 2 e 32 caracteres depois do `trim`.
  
  O nome do arquivo enviado nunca é usado para nada, nem para o caminho nem para o tipo.

### 2. Identificação do formato pelos bytes

- **Só três formatos:** o tipo é descoberto pela assinatura no começo do arquivo, nunca pelo
  `Content-Type` nem pela extensão. São aceitos:
  - **WAV** (`RIFF`....`WAVE`, PCM inteiro ou float);
  - **MP3** (cabeçalho `ID3` ou sincronismo de quadro);
  - **OGG com Vorbis** (`OggS` e o cabeçalho Vorbis).
- **O resto é recusado,** antes de qualquer decodificação: Opus, FLAC, AAC/M4A, WMA, vídeo,
  executáveis, ZIP, HTML, SVG e qualquer outra coisa. Opus e FLAC podem entrar depois.

### 3. Decodificação com limites

- **Decodificador em Rust puro,** o `symphonia`, com só os recursos `wav`, `pcm`, `mp3`, `ogg` e
  `vorbis`.
  - Nada de `ffmpeg`, processo externo nem biblioteca C de codec. Parser de mídia escrito em C é
    a origem clássica de execução remota por arquivo malicioso, e o Rust seguro tira essa classe
    de falha.
- **Uma faixa só, e de áudio:** arquivo com mais de uma faixa, ou com faixa de vídeo ou imagem,
  é recusado.
- **Formato declarado conferido antes de decodificar:**
  - taxa de amostragem entre 8 kHz e 96 kHz;
  - 1 ou 2 canais;
  - se o cabeçalho declarar duração, no máximo 5 s.
- **Limite durante a decodificação:** o cabeçalho pode mentir. Por isso o decodificador para e
  recusa ao passar de 5,2 s de amostras decodificadas. É isso que barra a "bomba" (um MP3 de
  512 KB a 8 kbps tem uns 8 minutos), e não o cabeçalho.
- **Roda isolada do resto:** num `spawn_blocking`, com tempo máximo de 2 s, e no máximo dois ao
  mesmo tempo no processo (um semáforo). Um arquivo feito para travar o decodificador não derruba
  o servidor.
- **Pânico vira erro:** a decodificação roda dentro de `catch_unwind`. Um pânico do decodificador
  vira `400`, não um processo caído.
- **Amostras inválidas recusam o arquivo:** `NaN` e infinitos no WAV float são recusados, e não
  convertidos.
- **Áudio vazio recusado:** silêncio total, ou menos de 0,1 s de som, é recusado.

### 4. Geração do áudio novo

- **Formato normalizado:** canais misturados em mono e reamostragem para 48 kHz (`rubato`, em
  Rust puro).
- **Volume normalizado:** pico em -1 dBFS e loudness limitada (RMS máximo de -14 dBFS). Isso
  protege os ouvidos de quem está na chamada contra um som saturado de propósito.
- **Re-codificado pelo servidor:** WAV PCM de 16 bits, mono, a 48 kHz, com cabeçalho de 44 bytes
  escrito à mão.
  - Tudo do original fica para trás: metadados ID3 (que podem levar imagens), comentários Vorbis,
    pedaços extras do RIFF e qualquer byte depois do fim do áudio.
  - Um poliglota, um arquivo que é MP3 e HTML ou ZIP ao mesmo tempo, sai só áudio.
- **Por que não usar antivírus (ClamAV):** o que é guardado são só amostras geradas pelo próprio
  servidor, sem nenhum byte do arquivo enviado. Não sobra lugar para carga escondida, então o
  antivírus não acrescentaria proteção, só uma dependência pesada.
- **Tamanho guardado:** no máximo 5 s × 48.000 × 2 bytes, ou ~480 KB por som, e ~3,8 MB por
  servidor cheio.

### 5. Entrega (`GET /sounds/{id}`)

- **Só para membros:** com Bearer, e só para quem é membro do servidor do som. Os outros recebem
  `404`, nem `403`, para não revelar que o som existe.
- **Cache imutável:** o id muda a cada versão, então o cache pode ser longo (`immutable`).
- **Cabeçalhos fixos:**
  - `Content-Type: audio/wav`;
  - `X-Content-Type-Options: nosniff`;
  - `Content-Security-Policy: default-src 'none'; sandbox`;
  - `Content-Disposition: attachment; filename="som.wav"`;
  - `Cross-Origin-Resource-Policy: same-site`.

### 6. No client (defesa dupla)

- **Leitura estrita do WAV:** o desktop não confia que o servidor validou. Antes de tocar ou
  guardar, ele lê o WAV com um leitor próprio e estrito, e aceita só:
  - o cabeçalho de 44 bytes;
  - PCM de 16 bits, mono, a 48 kHz;
  - o tamanho declarado igual ao real;
  - no máximo 5,2 s.
  
  Se algo falhar, o som é ignorado e fica registrado no log.
- **Cache local:** nomeado só pelo UUID, com caminho montado pelo app e nunca com texto vindo da
  rede.
- **Envio:** o client também confere o tamanho (até 512 KB) antes de enviar, só para dar um erro
  mais rápido. Quem decide é o servidor.

## Fora do escopo

- **Sons padrão do app** e sons usados em vários servidores (os "sons globais" do Discord).
- **Volume por som,** definido por quem enviou.
- **Cortar o áudio no app:** quem envia já manda o trecho certo.
- **Entrada e saída da chamada com som próprio.**
- **Opus no armazenamento:** reduziria o tamanho para uns 40 KB por som, mas pede a `libopus` em
  C no servidor. Fica para quando o espaço do banco pesar.
- **Tocar sons na web.** Ela está congelada.
- **Mais de 8 sons,** por exemplo com um plano pago.

## Pontos de atenção

- **Espaço no banco:** 8 sons de 480 KB são ~3,8 MB por servidor. Com 100 servidores cheios, são
  ~380 MB, o que pesa no Postgres do plano gratuito. Por isso os limites ficam numa constante e o
  Opus fica anotado. Medir o tamanho do banco depois de liberar.
- **Eco com caixa de som:** se a mixagem entrar depois do ponto em que o WebRTC toma a referência
  do cancelamento de eco, quem usa caixa de som devolve o som da mesa pelo microfone. A primeira
  issue verifica onde a referência é tomada no `NeedMorePlayData`. Se não der para entrar antes,
  o som da mesa precisa entrar como referência também.
- **Spam:**
  - o intervalo de 3 s por pessoa é o mínimo;
  - o dono pode desligar a mesa no servidor (um sexto interruptor, `sounds_enabled`, ligado por
    padrão);
  - cada pessoa pode desligar a mesa para si.
- **Conteúdo ofensivo:** a validação garante só que o arquivo é áudio seguro, não o que ele diz.
  Quem envia é sempre o dono ou um moderador escolhido, e o registro de moderação guarda quem
  enviou e quem apagou.
- **Dependências novas no servidor:** `symphonia` (só os recursos acima) e `rubato`. São crates
  grandes, mas em Rust puro. Escrever decodificador de MP3 e Vorbis à mão seria pior em todos os
  sentidos. Conferir as versões no `cargo audit` e no Dependabot.
- **Memória no envio:** decodificar 5,2 s em estéreo float a 96 kHz dá uns 4 MB por envio, com
  no máximo dois ao mesmo tempo. Isso cabe no plano gratuito do Render.

## Plano de testes (obrigatório, sobretudo a segurança)

**Testes de integração do servidor (`server/tests/sounds.rs`), um por arquivo malicioso.** Cada
caso recebe `4xx` com o código certo, e a tabela continua vazia:

- arquivos que não são áudio, mesmo com nome terminado em `.mp3`:
  - um executável (`MZ`);
  - um ZIP;
  - um HTML com `<script>`;
  - um SVG;
- formatos de áudio fora da lista: OGG com Opus, FLAC e M4A;
- um OGG com uma faixa de vídeo (Theora);
- um MP3 de 8 kbps com 8 minutos, que cabe em 512 KB, mas passa de 5 s;
- um WAV com o cabeçalho dizendo 1 s e os dados com 60 s;
- um WAV com o cabeçalho dizendo 4 GB de dados e o arquivo com 1 KB;
- um WAV truncado no meio do cabeçalho;
- um WAV com 8 canais;
- um WAV a 192 kHz;
- um WAV float com `NaN`;
- um arquivo vazio;
- um arquivo só de silêncio;
- 513 KB de corpo (`413`);
- um poliglota MP3 + HTML: é **aceito**, e o áudio guardado não contém o trecho HTML;
- um MP3 com uma imagem de 400 KB no ID3: é aceito, e o áudio guardado não tem a imagem.

**Regras de acesso:**

- membro comum não envia nem apaga; moderador só com o interruptor ligado; o dono sempre;
- o nono som é recusado, inclusive com dois envios ao mesmo tempo;
- quem não é membro recebe `404` no `GET /sounds/{id}`;
- os cabeçalhos de segurança estão presentes em toda resposta.

**Tocar:**

- fora da voz, recusado;
- em timeout, recusado;
- dois toques em menos de 3 s: o segundo é recusado;
- o `SOUND_PLAY` chega aos membros do servidor (teste de WS).

**Unidade:**

- o pipeline gera um WAV válido, mono, a 48 kHz, com o pico abaixo de -1 dBFS;
- o leitor estrito do client recusa cada variação de cabeçalho.

**Fuzzing:**

- um alvo do `cargo fuzz` para a função de validação do servidor e outro para o leitor do client;
- rodar ao menos 30 minutos antes de liberar, sem pânico, travamento ou estouro de memória;
- o corpus guarda os arquivos de teste acima.

**Script `scripts/teste-desktop-sons.ps1`:**

- o dono envia um MP3 e um WAV;
- duas contas na mesma chamada: um clique toca o som para as duas;
- a conta com a mesa desligada não ouve;
- o nono envio dá a mensagem de limite;
- um arquivo renomeado (`.exe` como `.mp3`) dá a mensagem de formato.

## Issues (a quebrar depois da triagem)

1. **Investigação curta:** mixar um WAV fixo na saída pelo `NeedMorePlayData` e ver onde fica a
   referência do cancelamento de eco. O resultado decide como a mixagem entra.
2. **Servidor, o pipeline de validação:** o módulo isolado com os testes de arquivos maliciosos e
   os alvos de fuzzing, ainda sem rotas. É a parte que precisa de mais cuidado, por isso vem
   sozinha.
3. **Servidor, rotas e eventos:** a migração, as rotas, os limites, os interruptores, o tocar com
   o intervalo e os eventos.
4. **Desktop, gerenciar:** a aba "Sons" nas configurações do servidor.
5. **Desktop, tocar:** a mesa na chamada, o cache, a mixagem e as opções na aba Áudio.
