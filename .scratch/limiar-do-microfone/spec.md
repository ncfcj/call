# Limiar de acionamento do microfone (sensibilidade de entrada)

Status: ready-for-agent
Prioridade: alta (3) — com o microfone aberto, respiração e teclado vão para a chamada; mexe pouco no código
Depende de: nada. Mexe na porta do microfone do patch em `vendor/webrtc-sys` (issue 04 dos ajustes
do desktop).

## Objetivo

Hoje o microfone tem dois modos:

- **Sempre aberto:** sem mute, tudo o que ele capta vai para a chamada, inclusive respiração,
  teclado e o barulho da sala.
- **Apertar para falar:** abre só com a tecla apertada (`ptt.rs`).

Esta spec acrescenta o meio-termo do Discord, a **detecção de voz por limiar**: o microfone só
transmite quando o som captado passa de um nível escolhido pela pessoa, e fecha de novo pouco
depois que ela para de falar.

**Nas Configurações, aba Áudio, "Modo de entrada":**

- **Detecção de voz.** Dentro dele:
  - **"Ajustar automaticamente"**, ligado por padrão dentro deste modo: o app estima o ruído de
    fundo e põe o limiar um pouco acima dele;
  - **"Sensibilidade":** desligando o automático, uma barra de -100 dB a 0 dB. Atrás dela, um
    **medidor ao vivo** do nível do microfone, com uma marca no limiar. A parte do medidor acima
    do limiar fica verde, para a pessoa ver na hora se a voz passa e o ruído não.
- **Apertar para falar:** a tecla de hoje, que se move para cá. Neste modo, o limiar não vale.

**O indicador de "falando"** (a borda no nome, que vem do LiveKit) passa a acender só quando o
limiar abre. Assim os outros param de ver a pessoa "falando" com o barulho do teclado.

## Muda o que já existe

- **Hoje, sem a tecla de PTT, o microfone fica sempre aberto.** Para não mudar o comportamento de
  ninguém sem aviso, o modo padrão de quem já usa o app continua equivalente ao de hoje: Detecção
  de voz com o limiar **desligado**, em -100 dB, ou seja, sempre aberto. Instalação nova vem com
  o "Ajustar automaticamente" ligado. Ver "Pontos de atenção".
- **A tecla de PTT:** sai do campo solto "Apertar para falar" e vira o segundo modo. A escolha de
  tecla salva continua valendo. Quem tinha tecla configurada abre o app já no modo "Apertar para
  falar".
- **Os testes da porta do microfone** (o script da issue 04) são ajustados no mesmo commit, e não
  apagados.

## Como funciona

A porta do microfone (`GatedTransport::RecordedDataIsAvailable`, no patch do vendor) já decide, a
cada quadro de 10 ms, se o áudio passa. Hoje ela olha uma flag (`set_capture_gated`), controlada
pelo mute, pelo deaf e pela tecla de PTT. Ganha uma segunda condição, decidida ali mesmo na thread
de áudio:

```
passa = porta aberta (mute, deaf e PTT, como hoje)  E  (limiar desligado OU nível acima do limiar)
```

- **Nível:** o RMS do quadro em dBFS. São 480 multiplicações por quadro, um custo desprezível.
  Fica num atômico, que a tela lê para o medidor (uns 30 quadros por segundo bastam).
- **Ataque:** abre no primeiro quadro acima do limiar, sem atraso. Isso perde no máximo 10 ms do
  começo da fala. Um "pré-buffer" para não perder nada somaria atraso à chamada inteira, então não
  há pré-buffer.
- **Soltura (hangover):** depois que o nível cai, a porta continua aberta por **300 ms**. Sem
  isso, o fim das palavras e as pausas curtas entre sílabas seriam cortados, e a voz sairia
  picotada.
- **Com a porta fechada pelo limiar,** sai silêncio, como no mute de hoje. A captura e a faixa
  continuam ligadas, pelo mesmo motivo da issue 04: parar e voltar a captura gerava um chiado.
- **Ajuste automático:** roda em Rust, fora da thread de áudio, a cada 100 ms.
  - Lê o nível e guarda um histórico curto (uns 5 s).
  - Estima o ruído de fundo como um percentil baixo desse histórico (o 10º).
  - Põe o limiar em **ruído + 12 dB**, entre -70 dB e -20 dB.
  - Grava o limiar novo no atômico que a porta lê.
  
  É a única parte com lógica de verdade, e fica em `crates/core`, pura e testável.
- **Patch no vendor:** três atômicos novos (`threshold_db`, `level_db` e `hangover_ms`), as
  funções reexportadas pelo `libwebrtc` como o `set_capture_gated`, e a condição na porta. Fica
  num `.patch` novo, documentado no `vendor/README.md`.

## Escopo inicial

- **`crates/core`:** o tipo `InputMode` (`Voice { auto, threshold_db }` e `PushToTalk`) e o
  estimador do limiar automático, com testes.
- **Vendor:** a condição do limiar, o nível e a soltura na porta.
- **Desktop, aba Áudio:**
  - o "Modo de entrada";
  - o "Ajustar automaticamente";
  - a barra de sensibilidade com o medidor ao vivo.
- **Medidor fora de chamada:** a captura só existe dentro de uma chamada (o `PlatformAudio` nasce
  no `voice::connect`). Com as Configurações abertas fora de uma chamada, o app abre a captura do
  microfone escolhido só para o medidor e a fecha ao sair da aba.
  - Se a spec de cancelamento de ruído entrar antes, o "Testar microfone" dela usa a mesma
    captura.
- **`settings`:** o modo e o limiar salvos, com o teste de ida e volta.

## Fora do escopo

- **Uma rede neural de detecção de voz (VAD):** distinguir voz de teclado pelo tipo de som, não
  pelo volume. O RNNoise da spec de cancelamento de ruído devolve a probabilidade de voz de cada
  quadro de graça. Se ele entrar, um modo "Automático (por voz)" usa isso no lugar do nível. Fica
  anotado lá e aqui.
- **Soltura configurável.** Fica fixa em 300 ms, e só vira opção se alguém pedir.
- **Web,** congelada. O navegador não expõe a porta.
- **Aviso sonoro ao abrir ou fechar o microfone.**

## Pontos de atenção

- **Padrão para quem já usa:** ligar o automático para todos de uma vez mudaria a chamada de quem
  já está acostumado, e um limiar alto demais corta a voz de quem fala baixo. Por isso, só
  instalação nova vem com ele ligado (ver "Muda o que já existe"). O modal de novidades da versão
  avisa da opção nova.
- **O limiar mede o som cru:** a porta fica antes do processamento do WebRTC e, se existir, antes
  do cancelamento de ruído. Um teclado alto pode passar do limiar. Com o cancelamento de ruído
  ligado, o barulho que abriu a porta é removido depois, e chega silêncio. O mesmo vale para o
  aviso de "falando", que vem do LiveKit sobre o áudio já limpo.
- **Microfone com ganho automático do Windows:** alguns drivers sobem o ganho sozinhos no
  silêncio, e o ruído de fundo "anda". O ajuste automático acompanha isso; o manual, não. O texto
  da opção recomenda o automático.
- **Thread de áudio:** a condição nova não aloca, não trava e não registra log, como o resto da
  porta.
- **Clipes de áudio:** a tomada do microfone da spec de clipes fica depois da porta, então o
  clipe só grava a própria voz quando o limiar abriu. É o comportamento esperado.

## Plano de testes

- **Unidade (`crates/core`):**
  - o estimador põe o limiar em ruído + 12 dB num histórico só de ruído constante;
  - o limiar não sobe com falas curtas no meio, porque o percentil baixo ignora a fala;
  - o limiar respeita os limites de -70 dB e -20 dB;
  - o `InputMode` faz a ida e volta no `settings`, e uma configuração antiga, só com a tecla de
    PTT, vira `PushToTalk`.
- **Unidade (desktop):** o cálculo do nível em dBFS (silêncio dá -100 dB ou menos, e uma senoide
  de amplitude máxima dá cerca de -3 dB).
- **Vendor:** um teste pela interface do `libwebrtc` que passa quadros sintéticos pela porta:
  - abaixo do limiar, sai silêncio;
  - acima do limiar, sai o áudio;
  - depois da fala, a porta segue aberta por 300 ms e depois fecha;
  - o mute fecha mesmo acima do limiar.
- **Medição:** `scripts/medir.ps1`, cenário "chamada", com o limiar ligado. O resultado deve ficar
  igual ao da 4e, dentro do ruído.
- **Script `scripts/teste-desktop-limiar.ps1`, com duas contas:**
  - com o limiar em -40 dB, a ana digita sem falar: a bia não ouve nada, e a borda de "falando"
    da ana não acende;
  - a ana fala: a bia ouve sem cortes no começo nem no fim das frases;
  - o medidor mexe com a voz e fica verde acima da marca;
  - o "Ajustar automaticamente" com um ventilador ligado: o limiar sobe sozinho e o ventilador
    para de passar;
  - o modo "Apertar para falar" ignora o limiar;
  - uma configuração antiga com tecla de PTT abre no modo certo;
  - o medidor funciona fora de uma chamada.

## Issues (a quebrar depois da triagem)

1. **Vendor e core:** a condição do limiar, o nível e a soltura na porta, mais o `InputMode` e o
   estimador automático, com os testes. Fica com o limiar manual vindo das configurações, ainda
   sem tela.
2. **Desktop:** o "Modo de entrada", a barra com o medidor (dentro e fora de chamada) e a
   migração da tecla de PTT.

## Comments

### Triagem (02/12/2026)

- Três issues em vez de duas: o medidor fora da chamada vira a 03, porque exige abrir a captura
  só para ele.
- Padrão confirmado: quem já usa o app continua como hoje (sempre aberto, ou PTT se tinha tecla);
  só instalação nova vem com o ajuste automático.
