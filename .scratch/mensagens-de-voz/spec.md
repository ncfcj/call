# Mensagens de voz nos canais de texto

Status: needs-triage
Prioridade: baixa (19; nem urgente nem importante) — depende do armazenamento e dos anexos (10 e 33)
Depende de:

- o ADR de armazenamento de arquivos;
- a infraestrutura de anexos da spec de imagens no chat (envio em duas etapas, a tabela
  `attachments`, a entrega e a expiração junto da mensagem). Se esta spec vier antes, essa
  infraestrutura nasce aqui e as imagens a reaproveitam.

## Objetivo

- **Gravar:** quem pode escrever num canal de texto grava um áudio pelo próprio app, com
  **no máximo 1 minuto**, e o envia como mensagem.
- **Ouvir:** todos que têm acesso ao canal ouvem o áudio no histórico.
- **Como no WhatsApp e no Discord:**
  - **No campo de mensagem,** um botão de microfone começa a gravar. Durante a gravação aparecem
    o tempo correndo, uma onda ao vivo e os botões "Parar" e "Descartar". Em 60 s, a gravação
    para sozinha.
  - **Depois de parar,** vem a prévia: a pessoa ouve antes de mandar, e escolhe "Enviar" ou
    "Descartar".
  - **No histórico,** a mensagem de voz aparece com um botão de tocar e pausar, a forma de onda
    (que avança enquanto toca) e a duração. Um clique na onda pula para aquele ponto. Só um áudio
    toca por vez: tocar outro pausa o anterior.
- **Limites:**
  - de **1 a 60 segundos**;
  - **uma mensagem de voz por mensagem**, sem texto junto, como no Discord;
  - um rate limit por pessoa.
- **Só gravado no app:** não há envio de arquivo de áudio do computador. Isso é de propósito,
  para a segurança (ver a próxima seção).

## A escolha que deixa o arquivo seguro

**O servidor nunca recebe um arquivo de áudio "de verdade".** Ele não recebe MP3, OGG nem Opus. O
client manda só **amostras cruas** (PCM de 16 bits, mono, a 16 kHz), num WAV de cabeçalho fixo.
Quem codifica o áudio para guardar é o **servidor**.

Por que isso:

- **Um leitor muito simples:** para validar o que recebe, o servidor só precisa de um leitor de
  WAV estrito, de 44 bytes de cabeçalho com valores fixos. Não há decodificador de formato
  complexo exposto a quem envia, e é nesses decodificadores que mora a maioria das falhas
  exploráveis por arquivo malicioso.
- **Um tamanho que cabe:** 60 s a 16 kHz em 16 bits dão 1,92 MB, aceitáveis para enviar uma vez.
  A voz a 16 kHz (banda larga) soa como numa chamada boa.
- **Bytes gerados pelo servidor:** o que é guardado e entregue são só pacotes Opus gerados por
  ele, de uns 180 KB por minuto, a 24 kbps. Nenhum byte enviado pelo client é guardado.

## Segurança do arquivo

Cada etapa é obrigatória. Um envio que falhar em qualquer uma é recusado com `400` e um código de
erro próprio, e nada é gravado.

### 1. Recebimento (`POST /channels/{id}/attachments?kind=voice`)

- **Corpo bruto com limite próprio de 2 MB,** só nesse tipo de envio (60,5 s de PCM mais o
  cabeçalho). Acima disso, `413`, sem ler o resto.
- **Permissão antes de ler o corpo:**
  - a pessoa precisa ser membro do canal de texto e poder escrever nele;
  - quem está em timeout ou proibido de escrever no canal (governança) recebe `403`.
- **Rate limit:** 10 mensagens de voz a cada 10 minutos por pessoa.

### 2. Validação estrita

O leitor aceita **exatamente** um WAV e recusa qualquer outra coisa:

- os 44 bytes de cabeçalho: `RIFF`, `WAVE`, `fmt ` de 16 bytes e `data`, nessa ordem;
- PCM inteiro (formato 1), 1 canal, 16.000 Hz e 16 bits;
- os tamanhos do `RIFF` e do `data` iguais ao tamanho real do corpo, sem nenhum byte sobrando;
- duração (o tamanho de `data` dividido por 32.000 bytes por segundo) entre **1,0 s** e
  **60,5 s**. A folga cobre o arredondamento do client;
- **silêncio total ou quase total** (pico abaixo de -60 dBFS em toda a gravação): recusado como
  "nada foi gravado". Isso pega microfone mudo ou desconectado antes de virar uma mensagem vazia.

Nenhum `chunk` extra (`LIST`, `fact`, metadados) é aceito. Em resumo, o leitor só aceita o que o
próprio app gera.

### 3. Processamento

- **Normalização:** pico em -1 dBFS e loudness limitada, como nos sons do servidor. Uma gravação
  gritada não estoura nos fones de quem ouve.
- **Codificação em Opus** a 24 kbps, em quadros de 20 ms, pela `libopus`. É a biblioteca de
  referência, auditada e testada continuamente com fuzzing pelo OSS-Fuzz. Aqui ela só **codifica**
  amostras já validadas, e o servidor nunca decodifica nada vindo de fora.
- **Forma de onda:** 64 barras de pico, calculadas das amostras e guardadas no banco junto do
  anexo (64 bytes). A tela as desenha sem baixar o áudio.
- **Formato guardado:** os pacotes Opus num envelope próprio e simples:
  - um cabeçalho com a versão, a taxa e o número de quadros;
  - cada pacote com o tamanho dele antes (`u16`).
  
  Sem Ogg, porque só o app toca esse formato.
- **Isolamento:** num `spawn_blocking`, com tempo máximo de 3 s e um semáforo de dois ao mesmo
  tempo. Um pânico vira `400` (`catch_unwind`).

### 4. Entrega (`GET /attachments/{id}`)

As mesmas regras dos anexos de imagem:

- só para membros do canal da mensagem, e `404` para os outros;
- o pendente só para quem gravou, para a prévia;
- cache `immutable`;
- os cabeçalhos fixos:
  - `Content-Type: application/octet-stream`, porque o envelope é próprio;
  - `nosniff`;
  - `CSP sandbox`;
  - `Content-Disposition: attachment`;
  - `Cross-Origin-Resource-Policy`.

### 5. No client (defesa dupla)

- **Leitura do envelope com limites:** o desktop não confia que o servidor validou. Ele lê o
  envelope e recusa, se algo falhar:
  - uma versão desconhecida;
  - mais de 3.025 quadros (60,5 s);
  - um pacote maior que 1.275 bytes, o máximo do Opus;
  - um tamanho que não bate com o arquivo.
  
  No lugar do áudio aparece "áudio indisponível".
- **Decodificação:** pela `libopus` do client, com o buffer de saída de tamanho fixo.
- **Cache local:** em `AppData\Local\Call\anexos\`, o mesmo das imagens, nomeado só pelo UUID.

## Muda o que já existe

- **`Attachment` ganha `kind`** (`image` ou `voice`), com `serde(default)` e `image` como padrão,
  mais **`duration_ms`** e **`waveform`**, opcionais.
- **A tabela `attachments`** ganha `kind`, `duration_ms` e `waveform` (`bytea` de 64 bytes).
- **Uma mensagem com um anexo de voz** não aceita texto nem outros anexos. A validação da
  mensagem passa a olhar o tipo dos anexos.
- **A web congelada** mostra "[mensagem de voz, abra no app]".

## Escopo inicial

- **Gravação no desktop:**
  - a captura do microfone **escolhido nas Configurações**, a 48 kHz;
  - o app reduz para 16 kHz mono antes de enviar;
  - funciona dentro e fora de uma chamada (ver "Pontos de atenção" para a escolha de como
    capturar).
- **Composição:** o botão de microfone, a gravação com o tempo e a onda ao vivo, a parada
  automática em 60 s, a prévia e "Enviar" ou "Descartar".
- **Envio:** as duas etapas dos anexos (`kind=voice`), com a mensagem enviada logo em seguida.
- **Reprodução:** o player no histórico, com tocar e pausar, a onda com o progresso, pular pela
  onda, a duração e um áudio por vez. Toca na **saída escolhida nas Configurações**.
- **Servidor:** o leitor estrito, a normalização, o Opus, a forma de onda, os limites e o rate
  limit.
- **Dependências novas:**
  - a `libopus`, pelo crate `opus` ou `audiopus`, no servidor e no desktop;
  - um crate de captura e reprodução de áudio no desktop (ver "Pontos de atenção").

## Fora do escopo

- **Enviar arquivo de áudio do computador** (MP3 e outros): pediria um decodificador de formatos
  externos no servidor, como o da mesa de sons. Se um dia entrar, usa o pipeline daquela spec.
- **Transcrição do áudio** em texto.
- **Velocidade de reprodução** (1,5× e 2×).
- **Segurar para gravar e soltar para enviar,** o gesto do celular.
- **Mensagens de voz em mensagens privadas:** entram com a spec de mensagens privadas, pela mesma
  rota.
- **"Salvar áudio" no computador.**
- **Cancelamento de ruído na gravação:** se a spec de cancelamento de ruído entrar, a gravação
  pode passar pelo mesmo filtro. Fica anotado lá.

## Pontos de atenção

- **Como capturar fora de uma chamada (decidir na issue 1):** hoje o microfone só é aberto pelo
  áudio do WebRTC (`PlatformAudio`), dentro de uma chamada. Para gravar a qualquer hora, há dois
  caminhos:
  - **(a) Um crate de áudio do sistema,** como o `cpal` (WASAPI no Windows). É independente do
    WebRTC e funciona dentro e fora da chamada, porque o Windows deixa dois apps lerem o mesmo
    microfone. Serve também para tocar o áudio e para o medidor da spec do limiar. **É o caminho
    recomendado.** O risco é casar os ids de dispositivo do WebRTC, salvos nas Configurações, com
    os do `cpal`. Os dois nomeiam os dispositivos pelo nome do Windows, e o casamento é pelo
    nome, com o padrão do sistema quando não achar.
  - **(b) Um `PlatformAudio` só para gravar,** com uma tomada no `GatedTransport` (a mesma da
    spec de clipes). Evita uma dependência, mas amarra a gravação ao WebRTC, e dentro da chamada
    o microfone já está em uso por ela.
- **Gravar durante uma chamada:** a voz vai para a chamada **e** para a gravação. O app mostra
  um aviso discreto ("você está numa chamada; os outros também estão ouvindo") e não muta a
  chamada sozinho.
- **Permissão de microfone do Windows:** se o acesso de apps da área de trabalho ao microfone
  estiver desligado, a captura falha. O app mostra como liberar, em vez de um erro genérico.
- **Espaço:** ~180 KB por minuto em Opus. Isso é bem menos que imagens e cabe no object storage do
  ADR, com a expiração das mensagens limitando o total.
- **`libopus` é código C:** é a única parte em C exposta a dados, e só no client, que decodifica
  pacotes **gerados pelo servidor**. No servidor, ela só codifica amostras validadas. Manter a
  versão em dia pelo Dependabot.
- **Muitos áudios no histórico:** só o áudio que alguém toca é baixado. A forma de onda vem com a
  mensagem.

## Plano de testes (obrigatório, sobretudo a segurança)

**Testes de integração do servidor (`server/tests/voice_messages.rs`).** Cada caso recebe `4xx`
com o código certo, e nada é gravado:

- arquivos que não são o WAV do app:
  - um MP3;
  - um OGG Opus;
  - um WAV a 48 kHz;
  - um WAV estéreo;
  - um WAV de 8 bits;
  - um WAV float;
  - um WAV com um chunk `LIST` extra;
  - um executável renomeado;
- cabeçalhos que mentem ou ficam fora dos limites:
  - um WAV com o tamanho do `data` maior que o real;
  - um WAV com bytes sobrando depois do `data`;
  - um WAV de 0,5 s;
  - um WAV de 61 s;
  - 2 MB + 1 byte de corpo (`413`);
- um WAV só de silêncio;
- um anexo de voz junto de texto ou de outra imagem, no `POST /messages`.

**Casos que passam:**

- um WAV de 30 s com fala sintética é aceito;
- o arquivo guardado é o envelope Opus, menor que 200 KB, com 1.500 quadros;
- a forma de onda tem 64 barras;
- a duração no `Attachment` bate com a enviada.

**Acesso e vínculo:** as mesmas regras dos anexos de imagem (não membro dá `404`, timeout dá
`403`, os cabeçalhos estão presentes e a expiração leva o áudio junto), e o `MESSAGE_CREATE` leva
o anexo com a forma de onda.

**Unidade:**

- o leitor estrito do servidor, com cada variação de cabeçalho;
- o leitor do envelope no client, com versão errada, quadros demais, pacote grande e arquivo
  truncado;
- a redução de 48 kHz para 16 kHz;
- a ida e volta: PCM, Opus no servidor e PCM no client, com a mesma duração;
- o corte da gravação em 60 s.

**Fuzzing:** dois alvos do `cargo fuzz`, o leitor de WAV do servidor e o leitor do envelope do
client, ao menos 30 minutos cada antes de liberar.

**Script `scripts/teste-desktop-mensagens-de-voz.ps1`, com duas contas:**

- a ana grava 10 s, ouve a prévia e envia: a bia vê a onda e a duração, toca o áudio e pula pela
  onda;
- a gravação para sozinha em 60 s;
- "Descartar" não envia nada;
- tocar um segundo áudio pausa o primeiro;
- gravar dentro de uma chamada mostra o aviso, e a chamada continua;
- o microfone desligado na privacidade do Windows mostra a orientação;
- a web mostra "[mensagem de voz, abra no app]".

## Issues (a quebrar depois da triagem)

1. **Investigação:** a captura e a reprodução com o `cpal` (o caminho a), dentro e fora de uma
   chamada, mais o casamento dos dispositivos pelo nome e o build da `libopus` no Windows e no
   CI. O resultado confirma ou troca o caminho.
2. **Servidor:** o leitor estrito, a normalização, o Opus, a forma de onda, os limites e as
   mudanças nos anexos, com os testes e o fuzzing. Usa a infraestrutura de anexos das imagens,
   ou a cria se vier antes.
3. **Desktop, gravar e enviar:** o botão, a gravação com a onda ao vivo, a prévia e o envio.
4. **Desktop, ouvir:** o player no histórico, o cache e o leitor do envelope. A web mostra a
   linha.
