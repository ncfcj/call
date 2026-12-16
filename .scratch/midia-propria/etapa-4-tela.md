# Etapa 4: a tela pelo Nexus

Status: ready-for-agent

Plano da Etapa 4 da [spec](spec.md), pedido pelo Nilton em 16/12/2026 depois da voz (v0.24.2).
A Etapa 3 (rede ruim) ainda não foi feita. O que a tela precisa dela, NACK/RTX, pedido de
quadro-chave e estimativa de banda, entra aqui.

## O que já existe

- **No `nexus-transporte`:** faixa de vídeo (`TipoMidia::Video`), H.264, VP8, VP9 e AV1 no
  `Codec`, `pedir_quadro_chave` e os eventos `PedidoDeQuadroChave` e `EstimativaDeBanda`.
- **O que falta no servidor:** o SFU só negocia e repassa áudio (`motor.rs`).
- **No `nexus-cliente`:** só voz (`falar`, `falar_trecho`, `Aviso::Voz`).
- **Protótipo da Etapa 0:** `prototipos/video-hw` fez captura WGC → NV12 na GPU → H.264 por
  hardware do Media Foundation, com 4K60 a ~7 ms e 76 MB no PC do Nilton. Ele só grava em
  arquivo, e não existe decodificador ainda.
- **No Call:** a captura é o `DesktopCapturer` do LiveKit (`screen.rs`) e entrega I420 na CPU. O
  desenho é o widget `shader` do PR 118 (`video.rs`), que recebe I420. O som da janela vem do
  `loopback.rs`.

## Os passos

Cada passo é um PR que funciona sozinho. A tela pelo LiveKit continua sendo o padrão até o
passo 5 ser aprovado.

### 1. A sala com vídeo (Nexus)

- O SFU aceita uma faixa de vídeo por pessoa (a tela) e repassa os quadros a quem assiste, sem
  decodificar.
- Quem entra no meio, ou perdeu pacotes, pede quadro-chave. O SFU junta os pedidos e repassa um
  só ao host, no máximo um a cada 300 ms.
- NACK/RTX ligados no vídeo: um pacote perdido é pedido de novo antes de virar quadro quebrado.
- Testes de contrato com os dois adaptadores, e um teste de sala com 1 host e 3 assistindo, com
  5% de perda simulada.

### 2. O cliente (Nexus)

- `nexus-cliente`: `publicar_tela` (uma faixa de vídeo), `Aviso::Tela { de, quadro }`,
  `Aviso::TelaNova` e `Aviso::TelaSaiu`, `pedir_quadro_chave(de)`, e a estimativa de banda como
  número.
- Crate novo `nexus-video`, com as interfaces `Codificador` e `Decodificador`:
  - quadro I420 ou NV12 na entrada;
  - taxa, fps e resolução trocáveis ao vivo;
  - "mande um quadro-chave agora".
- A primeira implementação é por software, o `openh264`. Ela roda no Linux, então dá para testar
  tudo na nuvem e no CI, e fica de reserva para quem não tem codificador por hardware.

### 3. A tela no Call, por software

- Com "Servidor de voz = Nexus", transmitir tela vai pelo Nexus.
- A captura continua sendo a do `screen.rs` (`DesktopCapturer`), e o caminho fica I420 → `openh264`
  → Nexus. Quem assiste faz `openh264` → I420 → o mesmo widget do PR 118.
- Trocar qualidade ao vivo (taxa, fps e resolução) sem republicar.
- O som da janela vai numa segunda faixa de áudio, Opus estéreo.
- Bom para 1080p30. O 4K60 por software pesa demais e fica para o hardware.

### 4. Hardware no Windows

- Codificador: o do protótipo (Media Foundation, NVENC/AMF/Quick Sync pelo MFT) atrás do
  `Codificador`, com captura WGC nossa e conversão para NV12 na GPU, sem passar pela CPU.
- Decodificador: o H.264 do Media Foundation com D3D11. Primeiro o NV12 é copiado para a CPU e
  sobe no widget (o shader passa a aceitar NV12). Depois, se a medição pedir, a textura vai
  compartilhada direto para o wgpu.
- Escolha automática: hardware quando houver, software quando não.

### 5. Medir e aceitar

- No PC do Nilton por Remote Control, com um medidor como o `medir_tela`:
  - 1080p60 e 4K60;
  - CPU e memória bem abaixo da v0.24, sem crescer em 1 h;
  - latência de tela o mais baixa possível: a meta do Nilton (16/12) é **10 ms** de ponta a
    ponta na rede local, medida etapa por etapa (captura, codificação, rede, decodificação, tela);
  - com 5% de perda, a imagem se recupera sozinha.

Fora desta etapa: cursor como metadado (fica para o controle remoto, Etapa 7) e câmera (Etapa 5).

## Som da transmissão e o que o Call já faz (pedido do Nilton, 16/12)

- **Som da tela com qualidade de música:** faixa de áudio própria (`TipoDePublicacao::SomDaTela`),
  separada da voz, Opus estéreo 48 kHz em modo música (CELT, banda cheia), ~128 kbps. A regra da
  voz abaixo de 50 kbps é só para a voz: o som da tela é pequeno perto do vídeo e vai junto dele.
  Sem cancelamento de eco, ruído ou ganho (como hoje no `screen.rs`).
- **Volumes separados:** quem assiste ajusta o volume da tela de alguém sem mexer no da voz dessa
  pessoa, como hoje (`stream_volume_key`, chave `identidade:tela`, de 0 a 200%). O cliente do Nexus
  entrega a tela, o som da tela e a voz como faixas distintas, então o Call aplica cada volume.
- **Nada do Call se perde:** escolher janela ou monitor, qualidade do host, prévia, parar
  transmissão, várias pessoas transmitindo, assistir em tela cheia. Cada passo confere a lista.
- **Nexus desacoplado:** `nexus-cliente` e `nexus-video` não conhecem o Call (nada de iced,
  settings ou chaves de volume). Eles só falam de faixas, quadros e amostras. A cola fica no
  Call (`desktop/src/nexus_*.rs`), para outro app poder usar o Nexus no futuro.

## Atraso de 10 ms e memória (pedido do Nilton, 16/12)

Vale para todos os passos:

- **Codificador:** sem B-frames, modo de baixa latência (zero-latency), um quadro entra e um sai.
  Quadro fatiado (slices) para a rede começar a mandar antes do quadro acabar. Recuperação por
  intra-refresh em vez de quadros-chave enormes, quando o codificador aceitar.
- **Sem espera no vídeo:** quem assiste não segura quadro em buffer de jitter. Decodificou, vai
  para a tela no próximo desenho. O SFU repassa pacote a pacote, sem montar o quadro.
- **Ritmo de envio:** os pacotes de um quadro saem espalhados em poucos milissegundos, sem rajada
  que encha fila do roteador.
- **Filas curtas e de tamanho fixo em todo lugar:** se uma etapa atrasa, o quadro velho é
  descartado (e, se preciso, pede-se quadro-chave) em vez de acumular. Isso segura o atraso e a
  memória ao mesmo tempo.
- **Memória:** buffers alocados uma vez e reaproveitados (texturas, quadros I420/NV12, pacotes).
  O medidor anota a memória a cada 30 s, e o teste de 1 h só passa se ela ficar plana.
- **Medição honesta:** cada quadro leva a hora da captura; quem assiste anota quanto levou cada
  etapa. Na Etapa 0, só o codificador por hardware levou ~7 ms, então os 10 ms são o alvo e o
  relatório mostra onde cada milissegundo vai.

## Pontos de atenção

- **Patente do H.264:** compilado do código-fonte, o `openh264` é BSD, mas a licença de patente da
  Cisco só cobre o binário dela. Para o uso do grupo não muda nada. Se um dia o app for
  distribuído em escala, o software de reserva pode virar VP8 (livre de royalties).
- **Quem decide a taxa é o nosso código:** a estimativa de banda só informa. A lição do PR 116
  vale aqui: não derrubar a qualidade por estimativa sem perda real.
- **A tela é mais de 90% do tráfego.** O upload do host vai uma vez ao servidor, e o servidor
  manda uma cópia para cada pessoa que assiste.
