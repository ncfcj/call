# Mídia própria: voz, tela e câmera sem o LiveKit

Status: resolved (o Nexus substituiu o LiveKit na v0.27.0; a etapa 8 é a `jogo-remoto`)
Prioridade: baixa (nem urgente nem importante agora) — projeto grande e de longo prazo; o Nilton
disse que o tempo não é problema. Vira média quando a tela estiver estável e a decisão da Etapa 0
for tomada.
Depende de: nada para começar (a Etapa 0 é só protótipo). A troca no Call depende das etapas 1 a 6.
Bloqueia (ou destrava melhor): `acesso-a-tela-compartilhada`, `jogo-remoto`, `chamada-p2p`,
`chamada-de-video`.

Escrita em 12/12/2026, com o LiveKit v1.9.4 no servidor, o SDK Rust `livekit` 0.12 no desktop (com
os patches de `vendor/`) e o PR #118 aberto mexendo na tela. O que é suposição minha, sem conferir no
código ou na documentação, está marcado com **[palpite]**.

## Objetivo

Trocar o LiveKit por uma pilha de mídia nossa, num projeto separado que o Call usa como usa o
LiveKit hoje: um servidor de mídia que roda no Docker do PC de casa e uma biblioteca Rust que o
desktop chama para entrar numa sala, publicar e assistir.

Os motivos:

- **Limites do SDK.** Não dá para trocar a qualidade de uma faixa sem republicar; cada publicação
  de tela prende ~40 MB no Windows; cada ajuste no áudio (volume por pessoa, porta do microfone,
  limiar, RNNoise) virou um patch em C++ dentro de `vendor/`.
- **Controle do caminho do vídeo.** Hoje o quadro sai da GPU (Windows Graphics Capture), desce para
  a CPU, vira I420, passa pelo codificador do libwebrtc e, em quem assiste, volta à CPU antes de
  subir para a textura do wgpu. Com o pipeline nosso, dá para ficar na GPU do começo ao fim.
- **Funcionalidades novas:** controlar a tela do host (estilo TeamViewer) e dividir o controle com
  latência de jogo (estilo Parsec), que pedem conexão direta, perfil de baixa latência e entrada
  remota segura.

## Resposta curta: o quão complexo é

É o maior projeto do Call até agora, maior que o app inteiro feito até a v0.23. Não é impossível:
as peças difíceis já existem como bibliotecas maduras ou quase. Mas o LiveKit esconde muita coisa
que passa a ser nossa, e o difícil não é "fazer funcionar", é **ficar tão bom quanto** em rede ruim.

O que o LiveKit (servidor e SDK com o libwebrtc) faz hoje por nós, do mais fácil ao mais difícil de
refazer:

| Peça | Dificuldade | Por quê |
| --- | --- | --- |
| Sinalização (entrar, sair, quem publica o quê) e tokens | Baixa | Já fazemos igual no gateway do Call |
| Criptografia (DTLS-SRTP), ICE, RTP, RTCP | Baixa | Vem pronto no `str0m` |
| Repassar pacotes entre pessoas (SFU básico) | Média | O loop é simples; o cuidado é com troca de camada e pedido de quadro-chave |
| Captura de tela, som de janela | Baixa | Já é quase nossa (`loopback.rs`, WGC); o SDK só embrulha |
| Codificar e decodificar vídeo por hardware no Windows | Média a alta | Três fabricantes de GPU, cada um com suas manias; precisa de reserva por software |
| Captura de câmera | Média | Media Foundation, formatos variados (MJPEG, NV12, YUY2) |
| Processamento do microfone (eco, ruído, ganho) | Alta | O AEC3 do libwebrtc é anos de ajuste; há porte em Rust puro (`sonora`), ainda novo |
| Buffer de jitter e disfarce de perda no áudio (o NetEQ do libwebrtc) | Alta | É o que faz a voz soar contínua com a internet oscilando; não há equivalente pronto em Rust |
| Estimativa de banda e controle de congestionamento | Alta | Já vimos o estrago que uma estimativa ruim faz (PR #116); o `str0m` tem uma, mas o ajuste é nosso |
| Conexão direta entre duas máquinas (NAT, TURN) | Média | Padrão conhecido (ICE com STUN e TURN), com o `coturn` no Docker |
| Entrada remota no Windows (mouse, teclado, controle) | Média | `SendInput` é simples; os limites (janelas de administrador, UAC, gamepad virtual) não |

Em tamanho, **[palpite]** de 9 a 15 meses de trabalho focado de uma pessoa até a chamada de vídeo
com câmera trocar o LiveKit sem perder qualidade, mais 2 a 4 meses para o controle remoto e o modo
de jogo. As etapas abaixo entregam valor no meio do caminho, e o LiveKit continua no ar até o
novo empatar.

## Antes de decidir: o que dá para fazer sem sair do LiveKit

Para ser honesto com a decisão:

- **Trocar a qualidade sem republicar** é possível no libwebrtc (`RtpSender::SetParameters` e
  reconfigurar o codificador); o SDK Rust é que não expõe. Seria mais um patch em `vendor/`.
- **Controle remoto estilo TeamViewer** cabe no LiveKit: os pacotes de dados (`publish_data`,
  confiável ou sem garantia) já levam mouse e teclado. A spec `acesso-a-tela-compartilhada` assume
  isso.
- **Modo Parsec** é onde o LiveKit realmente trava: o caminho passa sempre pelo servidor (um salto a
  mais) e pelos buffers do libwebrtc, e o SDK não faz conexão direta entre duas pessoas.

Ou seja: a pilha própria não é obrigatória para o TeamViewer, mas é para o Parsec, e é a saída de
vez para os patches e os limites de memória e CPU. Como o tempo não é problema, a recomendação é
seguir com a pilha própria, mas **sem desligar o LiveKit até a Etapa 6**.

## As opções de arquitetura

### A. Manter o protocolo WebRTC, trocar as implementações (recomendada)

Servidor de mídia nosso em Rust e cliente nosso em Rust, os dois sobre o
[`str0m`](https://docs.rs/crate/str0m/0.23.1) (WebRTC "sans-IO": sem rede nem threads próprias,
quem chama controla tudo).

- Prós: o fio continua WebRTC padrão (ICE, DTLS-SRTP, RTP), então **o cliente web no navegador
  continua funcionando** com o WebRTC do próprio navegador; o mesmo código no servidor e no app; o
  `str0m` roda em produção como SFU na Lookback, compila no Windows e tem simulcast, estimativa de
  banda e TWCC; "sans-IO" deixa testar rede ruim de forma determinística, sem rede de verdade.
- Contras: o `str0m` é pré-1.0 (0.23.1 em 08/2026) e não traz codificador, captura nem
  processamento de áudio; isso tudo é nosso.

### B. WebRTC com o `webrtc-rs`

O [`webrtc` 0.20](https://webrtc.rs/blog/2026/07/31/announcing-webrtc-v0.20.0) (07/2026) acabou de
ser reescrito sobre um núcleo sans-IO (`rtc`). API parecida com a do navegador, mais fácil de
começar. Mas é a primeira versão estável da arquitetura nova, a interoperabilidade com navegador é
testada à mão e a própria página diz que vazamento de memória e tempo de conexão não foram medidos.
Fica como plano B se o `str0m` travar em algo.

### C. Protocolo próprio sobre UDP ou QUIC (estilo Parsec)

Máximo controle e a menor latência possível, mas perde o navegador, o NAT traversal padronizado e a
criptografia pronta. **Não recomendo como base.** O modo Parsec (Etapa 8) pega o que interessa daqui
(conexão direta, sem buffer de vídeo, cursor separado) sem sair do WebRTC.

### D. Usar o libwebrtc direto, sem o SDK do LiveKit

Tira o SDK e o servidor do LiveKit, mas continua com o C++ do Google (build pesado, os mesmos
~40 MB, patches em C++). Resolve pouco do que motivou a troca.

### E. Outras bibliotecas que olhei

- **`mediasoup`** (crate Rust oficial, com o núcleo em C++): SFU maduro e muito usado. Só serve
  para o servidor; o app ainda precisaria de outra biblioteca, e a lógica da sala fica presa ao
  modelo dele. Boa alternativa para o servidor se o SFU sobre o `str0m` der trabalho demais.
- **`libdatachannel`** (C++, com o crate `datachannel`): leve e estável, mas é C++ por baixo e a
  ponte para o Rust é fina; voltaríamos a depender de build em C++.
- **GStreamer** (`webrtcbin` pelo `gstreamer-rs`): traz codificadores por hardware e captura
  prontos, mas instalar e empacotar o GStreamer no Windows pesa no instalador, e os buffers dele são
  difíceis de controlar, que é justamente o que queremos.
- **Pion** (Go, a base do servidor do LiveKit): o melhor ecossistema de WebRTC fora do navegador,
  mas é Go: o app desktop não usaria, e teríamos duas linguagens.

### Por que o `str0m`

1. **Rust puro, no servidor e no app.** Uma biblioteca, um jeito de depurar, sem C++ no build.
2. **Sans-IO:** ele não abre socket nem thread; a gente decide quando ler, mandar e acordar. Isso
   dá controle total dos buffers e da memória (o problema dos ~40 MB) e permite testar perda e
   atraso de rede em segundos, sem rede de verdade.
3. **Em produção como SFU** (Lookback), com simulcast, estimativa de banda e TWCC, testado no
   Windows.
4. **Mais estável que o `webrtc-rs`** neste momento, que acabou de trocar a arquitetura inteira.

O ponto fraco é ser pré-1.0, e trazer só o transporte. A Etapa 0 confirma a escolha antes de
qualquer código definitivo.

### Trocar o `str0m` depois, se precisar

O projeto já nasce com essa troca em mente. Tudo o que fala com a biblioteca WebRTC fica num crate
só, `nexus-transporte`, atrás de uma interface nossa e pequena:

- abrir e fechar uma conexão, com os candidatos e as chaves vindos da nossa sinalização;
- mandar um quadro já codificado (áudio ou vídeo) com o seu horário, e receber os quadros dos outros;
- mandar e receber pelo canal de dados (o controle remoto);
- avisos: pedido de quadro-chave, perda, estimativa de banda, estatísticas, conexão caiu.

O resto (áudio, vídeo, captura, codecs, buffer de jitter, as regras da sala no SFU, a sinalização) não
conhece o `str0m`. Ajuda que o `webrtc-rs` 0.20 também tem um núcleo sans-IO (`rtc`): os dois
funcionam pelo mesmo modelo de "entra pacote, sai pacote, avisa quando acordar", então a interface
cabe nos dois sem malabarismo.

Regras para manter a troca barata:

- **Nenhum tipo do `str0m` sai do `nexus-transporte`.** Nem nas assinaturas, nem nos erros.
- **As decisões ficam no nosso código:** quanto mandar (a taxa do codificador), qual camada cada um
  recebe, quando pedir quadro-chave. A biblioteca só informa números. Assim a lógica que mais dá
  trabalho de ajustar (lição do PR #116) não se perde na troca.
- **Os mesmos testes para qualquer adaptador:** a suíte de rede simulada (Etapa 3) roda contra a
  interface, não contra o `str0m`.
- **Na Etapa 0, o protótipo de eco é feito com os dois** (`str0m` e `webrtc-rs`), atrás da mesma
  interface. Custa poucos dias e prova que a fronteira está no lugar certo antes de construir em
  cima dela.

O custo de trocar, com isso: **[palpite]** de 3 a 6 semanas, quase tudo no SFU, que mexe mais
fundo no RTP (reescrever números de sequência ao trocar de camada, repassar sem decodificar). No
app, 1 a 2 semanas. Sem essa separação, seriam meses, com a biblioteca espalhada pelo projeto todo.

### SFU ou malha (mesh)

- **SFU (servidor repassa):** cada um sobe um fluxo só e o servidor distribui. É o modelo de hoje e o
  que escala para 5, 10 pessoas na subida de casa. **Padrão para salas de voz e tela.**
- **Malha (cada um manda para cada um):** sem servidor, mas a subida de cada pessoa multiplica pelo
  número de participantes. Só vale para **duas pessoas** (chamada privada, `chamada-p2p`) e para o
  **modo Parsec**. O mesmo cliente faz os dois: só muda com quem ele abre a conexão.

## Como fica o desenho (opção A)

Um repositório novo, o **Nexus** (`ncfcj/nexus`, privado), um workspace Rust com:

| Crate | O que faz |
| --- | --- |
| `nexus-proto` | Mensagens de sinalização (entrar, publicar, assinar, trocar camada, pedido de controle) e o formato do token |
| `nexus-sfu` | O servidor de mídia: binário, imagem Docker, uma porta UDP (como o 7882 de hoje) e uma TCP de reserva |
| `nexus-transporte` | A única parte que conhece o `str0m`: a interface de conexão e o adaptador (veja "Trocar o `str0m` depois") |
| `nexus-net` | O laço de rede (socket UDP, timers) em volta do transporte, usado pelo servidor e pelo cliente |
| `nexus-cliente` | A biblioteca que o Call chama: `Sala::entrar`, `publicar_audio`, `publicar_tela`, eventos |
| `nexus-audio` | Microfone e saída (`cpal`), eco/ruído/ganho, Opus, buffer de jitter, mixagem, volume por pessoa |
| `nexus-video` | Codificar e decodificar (hardware e software), conversão de cor na GPU, empacotamento |
| `nexus-captura` | Tela e janela (WGC), som da janela (loopback), câmera (Media Foundation) |
| `nexus-controle` | Entrada remota: protocolo, permissão, injeção no Windows (`SendInput`), gamepad |
| `nexus-bot` | Cliente de linha de comando para testes: entra numa sala, toca um arquivo, mede |

O Call muda pouco por fora: o servidor do Call continua assinando o token de quem entra (como faz
com o LiveKit hoje) e recebe os avisos de entrou e saiu do `nexus-sfu` (no lugar do webhook). No
desktop, `voice.rs` e `screen.rs` passam a chamar o `nexus-cliente` em vez do `livekit`, atrás de
uma interface comum para os dois conviverem durante a migração.

O Call usa o Nexus por dependência git com versão fixa (tag), sem ir para o crates.io.

## As etapas

Cada etapa tem uma entrega que dá para usar ou medir e um critério de aceite. Os tamanhos são
**[palpite]** em semanas de trabalho focado.

### Etapa 0 — Protótipos de risco e a decisão (2 a 3 semanas)

Antes de criar a estrutura toda, três protótipos descartáveis respondem o que pode matar o projeto:

1. **`str0m` fala com o navegador e consigo mesmo:** um eco de áudio Opus (o navegador manda, o
   servidor devolve) e dois clientes Rust na mesma sala. Mede o tempo de conexão.
2. **Vídeo por hardware no Windows, sem sair da GPU:** quadro do WGC (textura D3D11) → conversão
   BGRA→NV12 na GPU → codificador H.264 do Media Foundation (que cobre NVIDIA, AMD e Intel pela
   mesma API) → decodificador → textura. Mede CPU, memória e latência em 1080p60 e 4K60 no PC do
   Nilton, comparando com os números da v0.24.
3. **Eco e ruído em Rust puro:** o [`sonora`](https://docs.rs/crate/sonora/0.1.0) (porte do
   processamento de áudio do WebRTC, AEC3 incluso, 0.3 em 11/2026) contra o libwebrtc de hoje, com
   a mesma gravação de microfone e caixa de som. Se não empatar, o plano B é o
   [`webrtc-audio-processing`](https://github.com/tonarino/webrtc-audio-processing) (o mesmo C++
   do Google, empacotado pelo PulseAudio, sem o resto do libwebrtc).

Entrega: um ADR (`docs/adr/0003-...`) com a escolha da biblioteca WebRTC, do caminho de vídeo e do
processamento de áudio, e o nome e o lugar do repositório novo.

Aceite: os três protótipos rodando no Windows com números anotados no ADR.

### Etapa 1 — A fundação: sala, sinalização e o servidor repassando áudio (3 a 5 semanas)

- O repositório, o CI (fmt, clippy, testes, build no Windows e no Linux), a imagem Docker.
- Sinalização por WebSocket: entrar com token, lista de quem está e do que cada um publica, assinar
  e deixar de assinar, sair. Os avisos de entrou e saiu para o servidor do Call.
- O `nexus-sfu` repassando Opus entre N pessoas, numa porta UDP só (ICE-lite no servidor), com a
  reserva por TCP.
- O `nexus-bot` entrando, tocando um arquivo e gravando o que recebe.
- Métricas para o Prometheus (o painel da seção 6.6 do `LEIA.md` já existe).

Aceite: cinco bots numa sala no servidor de casa por uma hora, todos ouvindo todos, sem pacote
perdido em rede boa, memória do servidor estável.

### Etapa 2 — Voz de verdade no app (6 a 10 semanas)

É a etapa mais difícil de deixar boa, porque a voz é o que as pessoas usam o tempo todo.

- Microfone e saída pelo `cpal` (já usado no teste de microfone e no toque), com a troca de
  dispositivo ao vivo.
- Eco, ruído e ganho (o escolhido na Etapa 0), o RNNoise pelo `nnnoiseless` (já usado hoje via
  patch), a porta e o limiar do microfone, push-to-talk e detecção de voz. Tudo o que hoje é patch
  em C++ (`vendor/`) vira Rust comum.
- Opus com FEC (correção de perda embutida) e DTX (não manda nada no silêncio).
- **Buffer de jitter adaptativo com disfarce de perda:** a peça que substitui o NetEQ. Começa com o
  PLC do próprio Opus e um buffer que cresce e encolhe pela variação medida; esticar e encolher o
  áudio (time stretching) para não picotar quando o buffer muda de tamanho.
- Mixagem dos outros, volume por pessoa (sem patch), surdo, quem está falando (nível de áudio).
- No Call: a interface comum em `voice.rs`, uma opção escondida "voz nova" por canal ou por pessoa,
  e o LiveKit como padrão até o aceite.

Aceite: uma noite de uso real com o grupo (3 a 6 pessoas) na voz nova; latência de boca a ouvido
abaixo de 150 ms entre cidades; sem eco com caixa de som; com 5% de perda simulada a voz continua
inteligível; CPU e memória menores que as de hoje.

### Etapa 3 — Rede ruim, reconexão e NAT (4 a 6 semanas)

- Simulação de rede nos testes: perda, atraso, variação e queda, pelo próprio laço sans-IO
  (determinístico) e pelo `tc netem` no Linux do CI.
- Reconexão sem cair da sala (ICE restart) ao trocar de Wi-Fi ou o IP de casa mudar.
- NACK e retransmissão (RTX) para o vídeo, que vem a seguir.
- Estimativa de banda (a do `str0m`) ligada só no envio e com limites, aprendendo com o PR #116:
  não derrubar a qualidade por estimativa sem perda real.
- `coturn` no Docker do servidor de casa, para quem não sai por UDP e para as conexões diretas das
  etapas 7 e 8. No modo SFU ele quase não é usado, porque o servidor já tem porta aberta.

Aceite: a voz se recupera sozinha de 10 s sem internet; uma pessoa atrás de rede que bloqueia UDP
entra pela reserva TCP ou pelo TURN.

### Etapa 4 — Tela (6 a 10 semanas)

- Captura pelo WGC (escrita nossa, sem o `DesktopCapturer` do SDK), com o som da janela pelo
  `loopback.rs` que já existe.
- O caminho na GPU da Etapa 0: textura → NV12 → codificador por hardware (Media Foundation; NVENC,
  AMF e Quick Sync direto se o Media Foundation decepcionar) → RTP. Reserva por software: o
  `openh264` **[palpite: conferir a licença do binário da Cisco para distribuição]**.
- Do lado de quem assiste: decodificador por hardware → textura D3D11 → textura do wgpu, sem
  passar pela CPU, encaixando no widget `shader` que o PR #118 criou.
- **Trocar qualidade ao vivo**, sem republicar: o codificador muda resolução, fps e taxa na hora e
  manda um quadro-chave.
- Pedido de quadro-chave (PLI) de quem entra no meio, recuperação de perda com intra-refresh.
- Uma camada só no começo (a decisão de 12/12: todos veem o que o host manda). Camadas (simulcast)
  só se a câmera da Etapa 5 pedir.
- Cursor como metadado à parte (posição e formato pelo canal de dados), desenhado por quem assiste.
  Fica mais nítido e já prepara o controle remoto.

Aceite: 1080p60 e 4K60 no PC do Nilton com CPU e memória bem abaixo da v0.24, sem crescer em 1 h;
latência de tela (do quadro no host ao quadro em quem assiste) abaixo de 100 ms na rede local.

### Etapa 5 — Câmera e a chamada de vídeo (4 a 6 semanas)

- Captura de câmera pelo Media Foundation (ou o crate `nokhwa`), com prévia e escolha do
  dispositivo.
- O mesmo caminho de vídeo da tela. Aqui o simulcast faz sentido: três camadas por câmera, e o SFU
  manda a cada um a camada do tamanho do bloco em que a câmera aparece.
- A grade de vídeos no iced, com quem fala em destaque. O resto do que a pessoa vê está na spec
  `chamada-de-video`, que continua valendo.

Aceite: seis câmeras 720p e uma tela 1080p na mesma sala, pela subida de casa, sem travar.

### Etapa 6 — Migração e desligar o LiveKit (2 a 4 semanas)

- O cliente web fica para depois do desktop 100% pronto (decisão de 12/12). Quando chegar a vez, o
  navegador já tem WebRTC, então o `crates/voice` troca o SDK JS do LiveKit por uma ponte fina para
  o `RTCPeerConnection` falando a nossa sinalização. Até lá, o LiveKit pode ficar só para o web, ou
  o web fica sem voz: decidir no começo da etapa.
- A voz nova vira o padrão no desktop; uma versão depois, saem o `livekit` e o `vendor/` do
  desktop. O contêiner do LiveKit sai quando o web também tiver trocado (ou ficar sem voz).
- Atualizar `/health`, o monitor e o `LEIA.md`.

Aceite: duas semanas de uso real sem o LiveKit, sem regressão relatada.

### Etapa 7 — Controle remoto (estilo TeamViewer) (3 a 5 semanas)

Pode vir logo depois da Etapa 4, antes da câmera, se for mais importante.

- O que está na spec `acesso-a-tela-compartilhada` continua valendo: pedir, liberar, cortar na hora
  por um atalho local, indicador sempre visível, uma pessoa por vez.
- Mouse e teclado pelo canal de dados (SCTP), sem garantia de entrega para o movimento e com
  garantia para cliques e teclas. A identidade de quem manda vem da conexão (o SFU sabe quem é), e
  não de um campo da mensagem.
- No host, `SendInput`. Limites do Windows a deixar claros na tela: o app sem administrador não
  controla janelas abertas como administrador, e ninguém controla a tela do UAC (o TeamViewer usa
  um serviço do Windows para isso **[palpite]**; para nós, fica fora).
- Coordenadas pela tela compartilhada (só a janela, se for uma janela).

Aceite: controlar o PC de outra pessoa por 30 min, com o corte local funcionando sempre.

### Etapa 8 — Controle compartilhado com latência de jogo (estilo Parsec) (6 a 10 semanas ou mais)

- **Conexão direta** entre o host e cada convidado (ICE com STUN e o TURN da Etapa 3), sem passar
  pelo SFU. O áudio e o vídeo da sala continuam pelo SFU para os demais.
- Perfil de baixa latência: codificador sem quadros B, sem fila (um quadro por vez), taxa constante,
  intra-refresh em vez de quadro-chave inteiro; quem recebe desenha o quadro assim que chega, sem
  buffer de jitter de vídeo.
- Vários convidados com controle ao mesmo tempo; gamepad do convidado lido pelo `gilrs`. O gamepad
  virtual no host é o ponto difícil (a spec `jogo-remoto` lista as opções e o problema do driver
  com administrador).
- Indicador de latência na tela do convidado.

Aceite: latência do botão do convidado até o quadro voltar abaixo de 50 ms na rede local e de 80 ms
entre cidades próximas **[palpite]**, medida por um teste automático que pisca a tela.

## Onde roda o servidor

- O `nexus-sfu` vai para o `compose.yaml` do WSL no lugar do LiveKit, com as mesmas portas
  (7882/UDP, 7881/TCP) e a sinalização pelo túnel do Cloudflare, como hoje. Nada muda no roteador.
- O `coturn` entra no mesmo compose (Etapa 3), com uma faixa de portas UDP pequena.
- O IP público que muda: o problema é o mesmo de hoje com o LiveKit (descobre por STUN ao subir).
  Sendo nosso, dá para redescobrir sozinho de tempos em tempos.

## Pontos de atenção

- **Qualidade de voz é o que pode dar errado sem ninguém perceber nos testes.** Cada etapa de áudio
  precisa de uma noite de uso real antes de virar padrão.
- **Não reescrever o que não é gargalo:** a captura de som de janela (`loopback.rs`), o `cpal` e o
  `nnnoiseless` já são nossos e entram como estão.
- **Codecs e patentes:** H.264 por hardware é o mais compatível (navegador, todas as GPUs). AV1 por
  hardware só nas GPUs recentes; fica para depois, como opção.
- **Segurança:** o controle remoto é acesso total ao PC. As regras da spec
  `acesso-a-tela-compartilhada` valem; o canal é cifrado pelo DTLS; o token diz quem pode o quê.
- **Manutenção:** o LiveKit hoje se atualiza sozinho com correções de segurança. A pilha própria é
  nossa para sempre: dependências travadas, `cargo deny`, e o `str0m` e o `sonora` acompanhados.
- **Dois caminhos ao mesmo tempo** (LiveKit e o novo) durante as etapas 2 a 6 custam
  complexidade no Call. A interface comum tem que ser pequena, e a migração não pode ficar parada
  no meio por meses.

## Plano de testes

- Testes de protocolo sans-IO: duas pontas e o SFU no mesmo processo, com relógio falso e rede
  simulada (perda, atraso, reordenação). Rodam no CI em segundos.
- `nexus-bot` em salas cheias para carga e memória do servidor.
- Testes de codec com quadros fixos (cores, texto pequeno, movimento) e a diferença medida (PSNR).
- Medição no PC do Nilton por Remote Control em cada etapa de vídeo, como o exemplo `medir_tela`
  faz hoje.
- Áudio: gravações fixas de microfone com eco e ruído, comparando a saída com a do libwebrtc.

## Muda o que já existe

- Depois da Etapa 6: saem a dependência `livekit`, a pasta `vendor/` com os patches, o contêiner do
  LiveKit, o webhook do LiveKit no servidor e o SDK JS no cliente web.
- `voice.rs`, `screen.rs` e `dm_call.rs` passam a falar com o `nexus-cliente`.
- As specs `chamada-de-video`, `acesso-a-tela-compartilhada`, `jogo-remoto` e `chamada-p2p` foram
  escritas pensando no LiveKit; ao chegar nelas, revisar o "como funciona".

## Decisões do Nilton (12/12/2026)

- **Repositório novo**, separado do Call. O servidor de mídia roda como um contêiner à parte no
  compose, como o LiveKit hoje, e o Call usa a biblioteca cliente.
- **Navegador depois:** o cliente web só entra quando o app desktop estiver 100% pronto. A Etapa 6
  desliga o LiveKit no desktop e deixa o web como está até lá; como o protocolo é WebRTC padrão, a
  porta continua aberta.
- **Câmera antes do controle remoto** (a ordem das etapas 5 e 7 fica como está).
- **Nome: Nexus** (era Conduit até 12/12/2026). Repositório `ncfcj/nexus`, privado.
- **Opção A confirmada:** WebRTC sobre o `str0m`, com a fronteira do `nexus-transporte` para poder
  trocar pelo `webrtc-rs` se precisar.

