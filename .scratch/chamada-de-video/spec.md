# Chamadas de vídeo, privadas e em servidores

Status: ready-for-agent
Prioridade: alta (17) — o foco pedido pelo Nilton em 09/12/2026. Trabalho grande, em quatro
issues (`issues/01` a `04`); o limite de câmeras por sala ainda espera a subida de casa
Depende de: `compartilhamento-de-tela` 01 e `tela-melhorias` 01 a 03 (entregues até a v0.22). Nada
novo do lado do LiveKit.
Bloqueia: nada

Reescrita em 08/12/2026, depois da v0.23.0. A versão anterior era de antes do compartilhamento de
tela; esta parte do que a tela já faz. O que é suposição minha, sem conferir no código ou na
documentação, está marcado com **[palpite]**.

## Objetivo

Numa chamada de voz, seja num canal de voz de servidor ou numa chamada privada, cada pessoa pode
ligar a própria câmera, e todo mundo na chamada vê as câmeras ligadas.

## O que a pessoa vê

- **Botão de câmera** na barra da chamada, ao lado do mudo e do compartilhar tela. Ligado, fica
  destacado. A câmera nunca liga sozinha ao entrar numa chamada nem ao atender uma ligação.
- **Escolha da câmera** em Configurações, numa seção "Vídeo" (a aba Áudio vira "Áudio e vídeo"),
  com uma prévia pequena enquanto a aba está aberta. A câmera
  escolhida fica no `config.txt`, como o microfone (`settings.rs`). Sem nenhuma câmera, o botão fica
  desligado com a dica "Nenhuma câmera encontrada".
- **Na chamada**, cada pessoa com a câmera ligada tem o vídeo no lugar da bolinha dela, no mesmo
  bloco da faixa de voz (`tile_size` já calcula os blocos). Quem não ligou continua com a bolinha. A
  sua câmera aparece espelhada para você e normal para os outros.
- **Ampliar:** clicar num vídeo o leva para a área grande, a mesma em que se assiste a uma tela.
  Tela e câmera dividem essa área: só uma coisa ampliada por vez. Clicar de novo, ou no X, volta.
- **Na lista de canais**, quem está com a câmera ligada ganha um ícone de câmera ao lado do nome,
  como o AO VIVO da tela.
- **Chamada privada:** o mesmo botão e os mesmos blocos, nas duas pontas. Ligar a câmera não muda
  nada na ligação em si (tocar, atender, recusar).

## Como funciona (reaproveitando a tela)

| Parte | A tela hoje | A câmera |
| --- | --- | --- |
| Captura | `DesktopCapturer` do SDK, numa thread | Câmera própria (ver "Captura"), numa thread igual |
| Fonte | `NativeVideoSource`, `TrackSource::Screenshare` | `NativeVideoSource`, `TrackSource::Camera` |
| Camadas | `simulcast: true`, `screen::layers` (até três) | As mesmas funções |
| Bitrate | `bitrate` (~0,05 bit por pixel por quadro) | O mesmo, com um teto próprio **[palpite]** |
| Quem recebe | Só a tela assistida desce (`set_subscribed`) | Todas as câmeras descem, na camada do bloco |
| Camada | `auto_layer` pelo tamanho do bloco (`sensor`) | O mesmo, um `sensor` por bloco |
| Conversão | I420 → RGBA reduzido ao bloco (`screen::Limit`), numa `Task` | O mesmo caminho, um `Limit` por bloco |
| Estado no servidor | `VoiceState.screen` | `VoiceState.camera`, novo |

O que muda de verdade:

1. **Captura.** O SDK do LiveKit não abre câmera; ele só recebe quadros no `NativeVideoSource`. O
   `webrtc-sys` de `vendor/` também não traz o módulo de captura de câmera do libwebrtc
   (conferido: só há o `desktop_capturer`). Duas saídas:
   - o crate `nokhwa` (0.10, Media Foundation no Windows), que entrega quadros em MJPEG, YUYV ou
     NV12 e precisa converter para I420 (o `yuv_helper` do SDK tem as conversões);
   - Media Foundation direto pelo crate `windows` (`IMFSourceReader`, pedindo NV12), que o app já
     usa (0.62) para outras coisas do Windows.

   Proposta: começar pelo Media Foundation direto, por ser só Windows (como o resto do desktop) e
   evitar uma dependência a mais; o `nokhwa` fica de reserva se a captura direta der muito
   trabalho **[palpite]**. A primeira issue decide com um protótipo.
2. **Várias faixas descendo ao mesmo tempo.** Hoje só desce uma tela. Com câmeras, cada bloco
   assina a câmera da pessoa e pede a menor camada que enche o bloco. Quem sai da tela (faixa
   rolada, janela minimizada) deixa de assinar. O ampliado pede a camada maior que cabe nele.
3. **O estado `camera`.** `VoiceState` e `VoiceStateUpdate` (crate `proto`) ganham
   `camera: bool` com `#[serde(default)]`, como o `screen`. O servidor guarda em `VoiceFlags` e
   repassa. Serve para o ícone na lista de canais; dentro da chamada, a verdade continua sendo a
   faixa no LiveKit.
4. **O token.** `LiveKit::join_token` (`server/src/voice.rs`) só libera `microphone`,
   `screen_share` e `screen_share_audio`. Entra `camera`, e o teste
   `join_token_allows_only_the_microphone_and_the_screen_in_that_room` muda junto. O mesmo token
   serve ao canal de servidor e à chamada privada, então as duas ganham a câmera de uma vez.

## Qualidade

- **Padrão: a máxima que a câmera do host oferece**, como na tela (decisão do dono para a tela,
  estendida à câmera **[palpite]**). Na prática, o maior formato que a câmera anuncia, até 1080p,
  no maior fps dele até 30 **[palpite]**: webcams de 4K ou 60 fps existem, mas raras, e o
  libwebrtc já tem trabalho com isso.
- **Simulcast** com as camadas de `screen::layers`: para 1080p, 1080p, 540p e 270p. Num bloco da
  grade, quem assiste quase sempre pede a menor ou a do meio; a maior só sai quando alguém amplia.
  O dynacast (já ligado em `voice::connect`) para no host as camadas que ninguém pede.
- **Configurações** têm a escolha da qualidade da câmera (as que ela oferece, da maior para a
  menor), com a maior como padrão.
- **Quem assiste** escolhe a camada do vídeo ampliado pelo mesmo menu de resolução da tela
  (`set_video_quality`). Nos blocos pequenos é sempre a automática.

## Banda no servidor de casa

O LiveKit roda no PC do dono: tudo que alguém publica sobe para ele e desce dele para cada pessoa.
A subida da internet de casa é o limite.

- Conta **[palpite]**, com a regra de `bitrate`: uma câmera em 540p 30 fps gasta uns 0,8 Mbps; em
  270p, uns 0,2 Mbps; em 1080p, uns 3 Mbps. Numa sala de 5 com as 5 câmeras ligadas, vistas em
  blocos de 540p, o servidor envia 5 × 4 × 0,8 ≈ 16 Mbps. Com 10 pessoas (o
  `VOICE_MAX_PARTICIPANTS`), ≈ 72 Mbps. Se a subida de casa for menor que isso, os blocos caem
  para a camada de baixo sozinhos (o LiveKit faz isso pela banda), mas a voz não pode sofrer.
- Antes de liberar, medir a subida real do servidor e decidir um **limite de câmeras por sala**
  (proposta: sem limite em chamada privada, que tem só 2; nos canais, a decidir depois da medição
  **[palpite]**).
- A voz vem antes: se a banda apertar, o vídeo cai de camada ou congela, e a voz continua.
  Conferir que o LiveKit prioriza o áudio no congestionamento (ele prioriza, pelo que diz a
  documentação **[palpite]**) e testar com a banda limitada.

## CPU e memória

- **Codificar:** o simulcast com três camadas pesa no host. O `webrtc-sys` de `vendor/` só liga o
  NVENC (H.264) no build com a CUDA **[palpite]**, e o codec padrão do SDK é o VP8 **[palpite]**. Medir a CPU do
  host com a câmera em 1080p e em 720p antes de decidir se a padrão fica mesmo na máxima.
- **Decodificar e desenhar:** cada bloco converte só o tamanho dele (`screen::Limit`). Com 9 blocos
  de 270p, é bem menos do que uma tela 4K hoje.
- **A meta da 4e** (Plano de MVP) ganha um cenário próprio com vídeo: duas e cinco câmeras. Os
  cenários sem vídeo não podem piorar.

## Privacidade

- A câmera só liga pelo botão. Ao trocar de canal ou de chamada, ela desliga.
- A luz da câmera do Windows acende sozinha; o app não tenta escondê-la.
- Ao sair da chamada, fechar o app ou a câmera ser desligada no Windows (Configurações >
  Privacidade > Câmera), a captura para e a faixa sai da sala. Sem permissão, o aviso diz onde
  ligar.
- A prévia nas Configurações só abre a câmera enquanto a aba está aberta.

## Fora do escopo

- Câmera na web (a web está congelada). Quem estiver na web na mesma sala só não vê o vídeo; a voz
  dela não pode quebrar.
- Fundo desfocado, filtros e efeitos.
- Gravar a chamada.
- Ver a câmera e a tela da mesma pessoa ampliadas ao mesmo tempo.
- Câmera em Linux ou macOS (o desktop é só Windows hoje).

## Muda o que já existe

- `proto`: `VoiceState` e `VoiceStateUpdate` ganham `camera` (compatível com client e servidor
  antigos, pelo `serde(default)`).
- Servidor: o token libera `camera`; `VoiceFlags` guarda o `camera`.
- Desktop: a faixa da chamada mostra vídeo nos blocos; a área ampliada passa a servir à câmera e à
  tela; as Configurações ganham a seção de vídeo.
- Versão: MINOR.

## Issues

**12/12/2026:** o Nilton tirou a câmera do simulcast, como a tela no PR #118. Ela vai numa camada
só; o que esta spec diz sobre camadas por bloco não vale mais.

Em `issues/`, na ordem de ataque. A 01 decidiu a captura: Media Foundation direto, pelo crate
`windows` que o app já usa, sem o `nokhwa`.

1. **Captura da câmera** (protótipo): listar as câmeras, abrir uma, entregar I420 ao
   `NativeVideoSource` e publicar como `Camera`, com o token novo. Decide Media Foundation direto
   ou `nokhwa`. Já mede a CPU do host.
2. **Ver as câmeras na chamada:** vídeo nos blocos, a camada pelo tamanho do bloco, ampliar, o
   `VoiceState.camera` e o ícone na lista de canais. Vale para os canais e a chamada privada.
3. **Configurações de vídeo:** escolher a câmera e a qualidade, prévia, guardar no `config.txt`,
   trocar de câmera com a chamada aberta e a câmera USB tirada no meio.
4. **Banda e limite por sala:** medir a subida do servidor de casa, decidir o limite e testar a voz
   com a banda apertada.

## Plano de testes

Automatizados:

- `proto`: `VoiceState` e `VoiceStateUpdate` com e sem `camera` (como `voice_state_wire_format`).
- Servidor: o token libera `camera`, e só os quatro sources.
- `core` ou desktop: a câmera e a qualidade sobrevivem à ida e volta pelo `config.txt` (como
  `settings_survive_a_round_trip`); a escolha da qualidade padrão a partir dos formatos que a
  câmera anuncia; a conversão de NV12 (ou MJPEG) para I420 com quadros fixos.
- A camada pedida por bloco reaproveita os testes de `auto_layer`.

Funcional (`scripts/teste-chamada-de-video.ps1`, com duas janelas do app):

- Ligar e desligar a câmera num canal de voz e numa chamada privada; a outra janela vê e para de
  ver. O ícone aparece e some na lista de canais.
- Ampliar a câmera e voltar; ampliar uma tela com uma câmera ligada.
- Trocar de câmera com a chamada aberta; tirar a câmera USB no meio sem o app travar.
- Entrar numa chamada com a câmera desligada no Windows: aviso, sem travar.
- Uma pessoa na web na mesma sala continua falando e ouvindo.

Medição: `scripts/medir.ps1` com duas câmeras ligadas, comparado com a chamada só de voz; e a banda
do servidor de casa com 2 e 5 câmeras.

Regressão: a comum, com atenção a `teste-desktop-voz.ps1`, `teste-desktop-chamada-privada.ps1`,
`teste-compartilhamento-de-tela.ps1`, `teste-desktop-cpu-tela.ps1` e à medição da 4e sem vídeo.
