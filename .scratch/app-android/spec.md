# O Call no Android

Status: needs-triage
Prioridade: média (42; importante, não urgente) **[palpite]**, para você confirmar
Depende de: `email-e-2fa` issue 02 (sessões), antes de o app sair para outras pessoas. O resto do
que falta no servidor e no Nexus está nesta spec.
Conversa com: `chamada-de-video` (issue 04, banda por sala), `imagens-no-chat`, `arquivos-no-chat`
e `refatoracao-visual`.

**Decidido pelo Nilton em 21 e 22/12/2026:** os avisos vão pelo Firebase; o identificador é
`br.com.callserver.app`; a etapa 0 já começou (`tools/prototipo-android/`), com um Galaxy S23 Ultra.

**Em andamento:** a etapa 1 começou em 22/12/2026, a pedido seu, sem esperar o teste da etapa 0 no
celular (que decide a voz, não o chat). A primeira entrega é o app em `android/` e `crates/mobile`,
com tudo da etapa 1 menos os avisos e a leitura sincronizada, que dependem do servidor. A leitura
sincronizada veio em 23/12/2026, no servidor, no desktop e no Android.

**Decidido em 24/12/2026:** com a 0.1.0 testada em dois celulares, vêm as chamadas: voz, assistir à
tela e às câmeras, e a câmera do celular (etapas 2 a 4). **O celular não transmite a própria tela**, só
assiste à dos outros: a etapa 5 sai do plano. Da etapa 2 ficam para depois o Push-to-Talk, os sons de
entrada e saída, moderar pela chamada e, junto com os avisos, tocar com o app fechado e atender sem
desbloquear.

Escrita em 22/12/2026, sobre a v0.27.1 do Call e o Nexus em `6f731d3`. O que está como
**[palpite]** é sugestão minha, sem medição nem confirmação sua. As regras do Android foram
conferidas na documentação do Google em 21 e 22/12/2026 (links no fim).

## O pedido

> Cria uma especificação para uma versão do app para android, deixe visualmente simples no início
> mas funcional para mobile. O foco é as funcionalidades serem atendidas com excelência.

Como isso vira regra aqui:

- **Visual simples:** componentes padrão do Android, tema escuro, sem animação nem ilustração
  próprias. A refatoração visual não é pré-requisito.
- **Funcional para mobile:** feito para uma mão, para tela bloqueada, para rede que troca e para o
  Android que fecha apps. Não é o desktop encolhido.
- **Excelência:** cada funcionalidade só entra quando passa no critério dela (seção "O que é
  excelente"). É melhor entregar menos funcionalidades por vez do que todas pela metade.

## Resumo da proposta

1. **App nativo:** telas em Kotlin com Jetpack Compose e o miolo em Rust, o mesmo do desktop.
2. **Ordem:** chat e avisos primeiro, depois voz, depois ver tela e câmeras, depois mandar câmera,
   e por fim transmitir a tela do celular.
3. **O servidor ganha avisos por push** (Firebase). Sem isso, o celular bloqueado não toca, porque
   o Android fecha a conexão do app em segundo plano.
4. **Instalação por APK** na release do GitHub, como o instalador do Windows. A Play Store fica
   para depois.

## O que já serve e o que falta

Conferido no código:

| Peça | No Android |
| --- | --- |
| `proto`, `call-core` | Prontos: compilam para `aarch64-linux-android` (conferido com `cargo check`) |
| `sonora`, `nnnoiseless`, `ruopus`, `rubato` (eco, ruído, Opus, taxa) | Também passam no `cargo check` para o Android. Falta medir a CPU num celular |
| `api-client` | Serve, com um ajuste: o TLS do `reqwest` confere certificados pelo `rustls-platform-verifier`, que no Android precisa ser iniciado com o contexto do app |
| `nexus-cliente`, `nexus-transporte` | Prontos: compilam com o NDK 29 sem mudar uma linha (etapa 0, 22/12) |
| `nexus-video` | Compila (OpenH264), mas só tem H.264 por hardware no Windows. Falta o do Android (MediaCodec) |
| Voz (`desktop/src/nexus_voice.rs`) | O formato do pacote, a fila de cada pessoa e a mistura estão no crate do desktop, junto do `cpal`. Precisam sair para um crate dividido |
| Estado do chat (`desktop/src/chat.rs`) | 6.700 linhas presas ao `iced`. Não dá para reaproveitar direto |
| Servidor | Não tem push, nem guarda até onde você leu: as não lidas são contadas em cada app |

## Decisão 1: com que tecnologia

| Opção | A favor | Contra |
| --- | --- | --- |
| **A. Kotlin + Compose, miolo em Rust (recomendada)** | Chamada, tela bloqueada, Bluetooth, câmera e avisos usam as APIs do Android sem ponte. Teclado, seleção de texto e leitor de tela vêm prontos. A voz e o protocolo são os mesmos do desktop | Uma linguagem nova no projeto; duas camadas de tela para manter |
| B. `iced` também no Android | Um código de tela só | O `iced` não tem suporte oficial ao Android **[palpite, conferir]**; e serviço de chamada, push e câmera continuariam em Kotlin |
| C. Flutter ou React Native | Serviria também para iPhone | Terceira linguagem, e as partes difíceis (chamada, áudio, vídeo) continuariam nativas |
| D. O app web instalado (PWA) | Já existe uma base | Está congelado e sem voz, e o navegador não segura uma chamada em segundo plano como um app |

**Recomendação: A.** O difícil num app de chamada para celular é a integração com o sistema, não
desenhar telas, e é aí que o nativo ganha.

### Como o código se divide

```
android/                 projeto Gradle: telas (Compose), serviço de chamada, avisos, câmera
crates/mobile            a ponte (UniFFI) e o estado do app: sessão, WebSocket, conversas, chamada
crates/voice             saiu do desktop: pacote de voz, fila por pessoa, mistura, eco e ruído
crates/core, proto, api-client   como hoje
nexus-video (no Nexus)   ganha o H.264 do MediaCodec
```

- **O estado mora no Rust.** O Kotlin recebe retratos prontos ("a lista de conversas agora é
  esta") e manda ações ("envie este texto"). Regra de negócio não se repete em Kotlin.
- **`crates/voice` é obrigatório, não é faxina.** O pacote de voz do Call é um formato nosso (o
  quadro de 128 kbps mais a cópia de 64 kbps do anterior). Se o Android tivesse uma cópia própria,
  uma mudança num lado deixaria o outro mudo. O desktop passa a usar o mesmo crate, sem mudar de
  comportamento.
- **O desktop não é reescrito.** O `chat.rs` fica como está.
- **Quadros de vídeo não atravessam a ponte.** O MediaCodec desenha direto na superfície da tela.
  Pela ponte passam só comandos e estado.

**Versões:** Android 10 (API 29) ou mais novo **[palpite]**, porque a captura do som de outros apps
começa nele e o modo de voz do áudio nativo (AAudio) começa no 9. Alvo: Android 16
(API 36) no começo (ver "Na rede de casa"). Só `arm64-v8a` na release, mais `x86_64` para o emulador.

## Funcionalidades

"Etapa" é a ordem de entrega (ver "Etapas").

| Funcionalidade do desktop | No Android | Etapa |
| --- | --- | --- |
| Entrar, cadastrar, sair, sessão que não cai | Igual | 1 |
| Servidores, canais, membros, quem está online | Igual | 1 |
| Mensagens: ler, enviar, histórico, digitando, copiar | Igual, com rascunho guardado por conversa | 1 |
| Amigos: pedir, aceitar, recusar, desfazer | Igual | 1 |
| Conversas privadas e não lidas | Igual, com aviso no celular | 1 |
| Entrar por convite, sair do servidor | Igual, colando o código | 1 |
| Canal de voz e chamada privada | Igual, com tela bloqueada e Bluetooth | 2 |
| Mudo, ensurdecer, volume por pessoa | Igual | 2 |
| Detecção de voz, sempre aberto, Push-to-Talk | O Push-to-Talk vira um botão grande na tela da chamada | 2 |
| Cancelamento de eco e ruído | Igual, com o ajuste para celular da etapa 0 | 2 |
| Sons de entrada e saída, toque da chamada | Toca os de cada pessoa; o toque é o do celular ou o padrão do Call | 2 |
| Assistir à tela de alguém, com som | Igual, com zoom de pinça e tela deitada | 3 |
| Ver as câmeras | Igual | 3 |
| Ligar a sua câmera | Frontal e traseira | 4 |
| Transmitir a sua tela | Não: o celular só assiste (decidido em 24/12) | — |
| Moderação, criar servidor e canal, gerar convite | Expulsar, silenciar e tirar da chamada na 2; o resto depois | 2 e 6 |
| Trocar os próprios sons, restrições de canal, transferir servidor | Pelo desktop até a etapa 6 | 6 |
| Imagens no chat | Igual, com o seletor de fotos do sistema | feito (0.5.0) |
| Arquivos no chat | Ainda não existem no servidor. Entram no Android junto com o desktop | quando existirem |

**Não fazem sentido no celular:** tecla global, ponto na barra de tarefas, bandeja, escolha de
janela para transmitir e a correção do volume dos outros apps no Windows.

## As telas

Visual: Material 3 com as cores, as fontes e os ícones do desktop (desde a 0.3.0), num arquivo só
(`Theme.kt`). Claro ou escuro, como o celular estiver.

Três abas embaixo e uma tela de chamada por cima de tudo:

```
┌─────────────────────┐  ┌─────────────────────┐  ┌─────────────────────┐
│ Conversas           │  │ ‹ geral             │  │ Sala de voz    12:04│
│                     │  │                     │  │                     │
│ (A) Ana       14:02 │  │ Ana  14:02          │  │   ┌─────┐ ┌─────┐   │
│     oi, bora jogar? │  │ oi, bora jogar?     │  │   │ Ana │ │ Eu  │   │
│ (B) Bruno     ontem │  │                     │  │   └─────┘ └─────┘   │
│     Chamada perdida │  │ Eu  14:03           │  │   ┌─────┐           │
│                     │  │ já entro            │  │   │Bruno│ AO VIVO   │
│                     │  │                     │  │   └─────┘           │
│─────────────────────│  │ Ana está digitando… │  │                     │
│ ● Na sala de voz    │  │─────────────────────│  │ mudo  som  câm  sair│
│─────────────────────│  │ [ Mensagem...   ] ➤ │  │                     │
│ Conversas Serv. Você│  └─────────────────────┘  └─────────────────────┘
└─────────────────────┘
```

- **Conversas:** as privadas, da mais recente para a mais antiga, e os amigos com os pedidos.
- **Servidores:** a lista; tocar num abre os canais, com quem está em cada sala de voz.
- **Você:** conta, voz, avisos, dados móveis, sobre e sair da conta.
- **Barra da chamada:** com uma chamada em andamento, aparece no alto de qualquer tela, longe do
  teclado.
  Tocar nela volta para a chamada.

Regras de celular, valem em todas:

- botões de pelo menos 48 dp, com os da chamada embaixo, ao alcance do polegar;
- toda ação que no desktop é botão direito vira toque longo, e também um botão visível;
- o voltar do Android fecha o que está por cima e **nunca** desliga a chamada;
- o teclado empurra a caixa de mensagem sem esconder a última mensagem;
- letra grande do sistema e leitor de tela (TalkBack) funcionam;
- telefone em pé e deitado; em tablet e dobrável, a janela muda de tamanho sem perder o estado (o
  Android 17 não deixa mais travar a orientação em tela grande).

## Avisos (push)

### Por que precisa

Com o app em segundo plano, o Android congela a conexão. Hoje o servidor só avisa pelo WebSocket,
então uma ligação para um celular bloqueado viraria sempre chamada perdida. A saída padrão é o
**Firebase Cloud Messaging (FCM)**, gratuito, que acorda o app.

Com o app aberto ou em chamada, o WebSocket continua sendo o caminho. O push é para o resto.

### No servidor

- Tabela `devices`: usuário, sessão, token do FCM, nome do aparelho, último uso.
- `PUT /devices/@me` cadastra ou renova; sair da conta apaga. Token que o FCM recusar como
  inexistente é apagado.
- Um módulo `push`, com a chave do Firebase em segredo (como os outros em `deploy/wsl/`). Sem a
  chave configurada, o servidor funciona como hoje.
- O envio sai de uma fila própria: FCM lento ou fora do ar nunca atrasa mensagem nem chamada.

| Aviso | Quando | Validade |
| --- | --- | --- |
| Chamada chegando | `CALL_RING` para quem recebe | O que falta dos 30 s do toque |
| A chamada parou de tocar | Atendida em outro aparelho, cancelada ou perdida | 30 s |
| Mensagem privada | Mensagem de outra pessoa na conversa | 1 dia |
| Pedido de amizade | Pedido novo ou aceito | 1 dia |
| Canal de servidor | Só nos canais em que você ligar o aviso; desligado por padrão **[palpite]** | 1 hora |

**Privacidade:** o texto da mensagem **não** passa pelo Google. O push leva quem mandou e os ids; o
app busca o texto no nosso servidor e monta o aviso. Se a busca não responder em 5 s, aparece
"Nova mensagem de Ana".

### Lido em um, lido em todos

Com dois aparelhos, a contagem local não basta: ler no PC deixaria o aviso no celular. O servidor
passa a guardar a última mensagem lida por conversa (`PUT /channels/{id}/read` e o evento
`READ_UPDATE`). O desktop também passa a usar, e as não lidas dele sobrevivem a trocar de PC.

## Chamadas

### Receber

1. O push acorda o app, que registra a ligação no Android pela biblioteca **Core-Telecom** e mostra
   o aviso de chamada do sistema, com Atender e Recusar.
2. Com a tela bloqueada, ocupa a tela inteira. O Android 14 ou mais novo pode negar essa permissão;
   sem ela, a ligação aparece como aviso no topo, e o app explica como ligar.
3. Atender toca direto no áudio, sem precisar desbloquear o celular. As mensagens continuam
   protegidas pelo bloqueio.
4. Atendeu no PC, o celular para de tocar, e vice-versa.

### Durante

- **Serviço em primeiro plano** (`phoneCall` e `microphone`; a câmera dispensa o tipo dela, porque só filma com o app na tela), com o
  aviso fixo: nome, tempo, mudo e desligar. É o que mantém a voz com a tela apagada.
- **Canais de voz também usam o Core-Telecom.** Assim o botão do fone, o carro e o Bluetooth
  funcionam igual, e o Android sabe que há uma chamada.
- **Saída de som:** alto-falante, ouvido, fone com fio e Bluetooth, trocando na hora. Padrão:
  alto-falante no canal de voz e ouvido na chamada privada **[palpite]**. Na privada, a tela apaga
  perto do rosto.
- **Chegou uma ligação da operadora:** o Call fica em espera, com o microfone fechado, e volta
  sozinho quando ela acaba.

### A chamada não cai

Vale a sua regra de 16/12: só acaba quando a pessoa sai, fecha o app ou fica sem internet. No
celular isso exige três coisas que hoje não existem:

1. **Trocar de rede (Wi-Fi para 4G) sem cair.** O `nexus-cliente` abre o socket uma vez, preso ao
   endereço da rede de então. Ao perceber a troca, o app entra de novo na sala pela rede nova, e o
   Nexus já tira a conexão antiga da mesma pessoa. Se a medição mostrar pausa longa, o passo
   seguinte é migrar a conexão sem entrar de novo.
2. **Perceber que a conexão morreu.** Hoje, quando a mídia cai, o `nexus-cliente` só anota no log e
   espera o servidor avisar pelo WebSocket. Se a rede sumiu, esse aviso não chega e a chamada fica
   muda sem dizer nada. Ele passa a avisar o app sozinho. Isso melhora o desktop também.
3. **Esperar a rede voltar.** Sem rede nenhuma, o app mostra "Sem internet, reconectando" e tenta
   assim que o Android disser que há rede. O desktop desiste depois de 2 min; no celular, 5 min
   **[palpite]**.

Arrastar o app para fora dos recentes durante uma chamada **não** desliga: o aviso fixo continua lá,
com o botão de desligar **[palpite]**.

### Na rede de casa

O seu roteador não faz o retorno para o IP público, então quem está na sua casa fala com o Nexus
pelo endereço local. O Android 17 bloqueia tráfego para endereços locais sem uma permissão própria
(`ACCESS_LOCAL_NETWORK`), UDP incluído. Sem tratar isso, **a chamada funcionaria em todo lugar, menos
na sua casa**. A regra só vale para apps com alvo 37, então o app começa com alvo 36, que tem o
acesso liberado. O Google avisa que essa folga é temporária: ao subir para 37, o app pede a permissão,
com explicação, quando o Nexus só responder pelo endereço local.

### Celular e PC na mesma conta

O Nexus já deixa uma conexão por pessoa em cada sala. Entrar pelo celular tira o PC da chamada, com
o motivo na tela, e funciona como "passar a chamada para o celular".

**Um problema de hoje para corrigir antes:** o mudo, a tela e a câmera são guardados por pessoa, e
não por aparelho. Se você está na chamada pelo celular e o PC só reconecta, ele declara "não estou
em chamada, câmera desligada" e apaga os seus ícones para os outros. O servidor deve aceitar esse
estado só do aparelho que está na sala.

## Áudio

- **Entrada e saída:** AAudio direto, no modo de comunicação por voz. O `cpal` do desktop abre o
  AAudio, mas não deixa escolher esse modo (conferido na 0.18.2), e sem ele o Android não liga o
  cancelamento de eco do aparelho.
- **Eco:** só um cancelador por vez, o do aparelho ou o nosso (`sonora`). Os dois juntos estragam a
  voz. A etapa 0 mede em aparelhos reais e define o padrão; o outro fica como opção.
- **Ruído:** Desligado, Padrão e Avançado, como no desktop, se a CPU aguentar.
- **Qualidade:** a mesma voz de ~192 kbps. Quem está no celular ouve e fala igual a quem está no PC.

## Vídeo

### Assistir a uma tela

O PC transmite uma camada só, na qualidade máxima, e isso não muda. O celular tem que dar conta:

| Transmissão | Taxa (regra atual do app) | Por hora, em dados móveis |
| --- | --- | --- |
| 1080p a 60 fps | ~6 Mbps | ~2,8 GB |
| 1440p a 60 fps | ~11 Mbps | ~5 GB |
| 4K a 60 fps | ~25 Mbps | ~11 GB |

- **Decodificar por hardware** (MediaCodec, com o modo de baixa latência quando o aparelho tiver).
  Sem software de reserva acima de 1080p: esquentaria o aparelho.
- **O app pergunta ao aparelho** se ele decodifica aquele tamanho e fps antes de assistir. Se não,
  diz isso, em vez de mostrar uma imagem travada.
- **Em dados móveis**, assistir pede confirmação, com o gasto por hora. Dá para marcar "sempre".
- Pinça para zoom, tela cheia deitada e janela flutuante (picture-in-picture) ao sair do app.
- Se muita gente não conseguir ver 4K, a saída é o PC mandar uma segunda camada menor **só enquanto
  houver um celular assistindo**. Isso reabre a decisão de camada única (12/12), então só com a sua
  aprovação e com medição.

### Ver as câmeras

O Nexus hoje manda **todas** as câmeras para quem aceita câmera. Numa sala com nove câmeras em
1080p30, seriam ~28 Mbps no celular. O Nexus ganha a escolha por câmera (`escolhe_cameras`), igual à
que já existe para telas. O celular pede só as que estão visíveis e nenhuma com a tela apagada.

### Mandar a câmera

- CameraX direto no codificador por hardware, no mesmo H.264 (perfil Baseline, sem quadros B).
- **A imagem sai sempre em pé.** Girar o aparelho muda o tamanho do vídeo no meio da transmissão. É
  preciso testar que o desktop aceita isso, e que ele mostra vídeo em pé inteiro, sem cortar.
- Padrão 1080p30 **[palpite]**. Você decidiu câmera na qualidade nativa máxima, e no celular isso
  pode ser 4K60: ~25 Mbps de subida e aparelho quente. Está nas perguntas.
- O Android não deixa a câmera ligada em segundo plano sem aviso: fora do app ela pausa, e volta ao
  abrir.

### Transmitir a tela do celular (fora do plano desde 24/12)

O Android pede autorização a cada transmissão. O som é o dos apps que permitem captura; muitos apps
de vídeo e música não permitem, e o app avisa. Os avisos do sistema aparecem para quem assiste, e o
app lembra disso antes de começar.

## Bateria e dados

- Fora de chamada e em segundo plano: **nenhuma** conexão aberta, nenhum serviço, só o push.
- Presença: online com o app aberto ou em chamada; em segundo plano, offline, mas recebendo avisos.
- Em chamada com a tela apagada: só áudio.
- A voz gasta ~86 MB por hora **por pessoa falando**.
- **Economizar dados** (só em dados móveis, desligado por padrão): a sua voz vai no formato de
  ~48 kbps, que os apps atuais já sabem tocar. Reduz só o que você envia. As câmeras não abrem
  sozinhas.

## Segurança

- O cookie da sessão fica num arquivo cifrado com chave do Android Keystore e fora do backup do
  Google.
- **A sessão precisa aguentar rede ruim.** O servidor troca o token de sessão a cada uso e derruba
  a sessão se o antigo reaparecer depois de 10 s. No celular, a resposta se perder no caminho é
  comum, e a pessoa seria deslogada sem pedir. A issue 02 de `email-e-2fa` (2 min de tolerância,
  devolvendo o token novo) reduz isso. Mas quem perde a resposta e só volta a ter rede uma hora
  depois ainda cairia, então essa issue ganha mais uma regra: se o token novo **nunca foi usado**, o
  antigo ainda vale **[palpite, revisar o risco na issue]**.
- Só HTTPS. Nenhum segredo dentro do APK: o repositório do Call é público.
- O log do app não guarda texto de mensagem nem token, e tem um botão "Enviar log" para reportar.

## Instalar e atualizar

- **Release própria, separada da do Windows** (decidido em 23/12/2026): versão em
  `android/gradle.properties`, novidades em `android/CHANGELOG.md` e o workflow
  `release-android.yml`. As releases do Android nunca são a "latest" do GitHub, porque é nela que o
  app do Windows se atualiza.
- **Atualização** (adiantada da etapa 6, feita em 23/12/2026): o app confere a release nova ao abrir
  e a cada 6 h, mostra as novidades, baixa e instala. Na primeira vez a pessoa deixa o Call instalar
  apps. Do Android 12 em diante, o app pede para pular a pergunta seguinte, e o Android decide. Nunca
  durante uma chamada (a conferir na etapa 2).
- **Num Samsung**, o Bloqueador automático impede instalar e atualizar por fora da loja; é preciso
  desligá-lo.
- **Identificador:** `br.com.callserver.app`, do domínio que já é seu (aprovado em 22/12). **Não dá
  para trocar depois.**
- **A chave de assinatura não pode se perder:** sem ela, ninguém atualiza, só desinstalando. Fica
  no segredo do GitHub e numa cópia sua, fora do PC do servidor.

**A verificação de desenvolvedor do Google.** Desde 30/09/2026 ela vale no Brasil, mas por enquanto
só para as lojas participantes. Um APK baixado do GitHub ainda instala como sempre. Em 2027 ela
passa a valer para tudo, e um app sem registro só instala por um caminho que inclui esperar 24 h.

| Caminho | Custo | Limite |
| --- | --- | --- |
| **Conta de distribuição limitada (recomendada para começar)** | Grátis, sem documento | Até 50 aparelhos, cada um autorizado por link ou QR code |
| Conta completa | US$ 25 e documento | Sem limite de aparelhos |
| Play Store | US$ 25 | Conta pessoal nova precisa de 12 testadores por 14 dias seguidos antes de publicar |

A limitada pode virar completa depois; o contrário não. Nada disso trava as etapas 0 a 2.

## O que é excelente

Metas para medir em aparelho real, um intermediário e um topo de linha. Os números são
**[palpite]** até a etapa 0.

| O quê | Meta |
| --- | --- |
| Abrir o app e ver as conversas | até 1,5 s, com as últimas mensagens mesmo sem rede |
| Ligação tocar num celular bloqueado | até 3 s, em 95% de 50 tentativas |
| Atender até ouvir a outra pessoa | até 2 s |
| Trocar de Wi-Fi para 4G na chamada | até 3 s de silêncio, sem ação da pessoa |
| Chamada de 1 h com a tela apagada | 0 quedas, até 8% de bateria |
| Eco no alto-falante | quem está do outro lado não se ouve |
| Assistir a 1080p60 | 60 fps estáveis por 30 min, sem o aparelho reduzir por calor |
| Atraso a mais da tela em relação ao desktop | até 50 ms |
| Travamentos | menos de 1 a cada 500 aberturas |

**Teste em todas as etapas:** Android puro (Pixel ou Motorola), Samsung e Xiaomi. Os dois últimos
têm economia de bateria própria, que é a causa mais comum de ligação que não toca.

## Etapas

Cada uma termina num APK que dá para usar.

### Etapa 0: o que pode dar errado

Protótipos descartáveis, num celular de verdade:

1. compilar o `nexus-cliente` para Android e falar numa sala com o desktop por 30 min, com a tela
   apagada;
2. eco: o cancelador do aparelho contra o `sonora`, em alto-falante, em três aparelhos;
3. decodificar as transmissões de 1080p60, 1440p60 e 4K60 do desktop;
4. push de chamada com o celular bloqueado há mais de 1 h.

Entrega: um ADR com as escolhas e os números. **Se o item 1 ou o 4 falhar, a proposta muda antes de
qualquer tela ser feita.**

### Etapa 1: chat e avisos

O projeto `android/`, `crates/mobile`, o push e a leitura sincronizada no servidor, e as linhas da
etapa 1 da tabela. Aceite: uma semana usando só o celular para conversar, sem mensagem perdida nem
aviso repetido.

### Etapa 2: voz

`crates/voice` dividido com o desktop, chamadas recebidas e feitas, canais de voz, Bluetooth, troca
de rede e o estado por aparelho. Aceite: as metas de chamada da tabela, nos três aparelhos.

### Etapa 3: assistir

H.264 por hardware no `nexus-video`, tela com som, câmeras com `escolhe_cameras` e janela flutuante.
Aceite: 30 min de 1080p60 e uma sala com quatro câmeras.

Feito como está, com uma diferença: o celular decodifica com o `MediaCodec`, no Kotlin, direto na
superfície da tela, e o `nexus-video` não entra no app. Sair do app assistindo encolhe a imagem numa
janela flutuante.

### Etapa 4: a câmera do celular

Aceite: o desktop vê a imagem sempre em pé, também ao girar o aparelho e trocar de câmera.

Feita no código. A câmera desenha numa textura, que vai para a prévia e para o codificador, já em
pé: girar o aparelho reabre o codificador no outro formato. Se o aparelho não codifica 1080p, o app
desce um degrau. Só sai vídeo enquanto alguém vê. Falta conferir em aparelho real: a câmera frontal,
o giro e a taxa de quadros.

### Etapa 5: a tela do celular

Fora do plano desde 24/12/2026.

### Etapa 6: igualar o resto

A gestão que ficou no desktop, tablets com duas colunas e a paleta da refatoração visual.

## Qualidade e entrega

- **CI:** um job Android nos PRs que mexem em `android/`, `crates/` ou no próprio job, com lint,
  testes, build e um teste de fumaça no emulador. O APK de teste sai como artefato, como o "Exe de
  teste". Começa fora do `ci-ok` e entra quando ficar estável.
- **O Nexus é privado:** o job usa o mesmo segredo `NEXUS_SSH`. O alvo Android entra no `deny.toml`.
- **Testes:** a lógica nova fica no Rust, com teste de unidade e de mutação como hoje. No Kotlin,
  testes das telas principais e do serviço de chamada.
- **Compatibilidade:** todo campo novo no protocolo tem valor padrão. Um desktop antigo continua
  funcionando com o servidor novo.
- **Na nuvem**, montar o APK aqui exige liberar o host `dl.google.com` no ambiente do projeto. O CI
  do GitHub não precisa disso. Bluetooth, eco e bateria só se testam em celular de verdade, com
  você.

## Fora do escopo

iPhone, Android Auto e relógio, versão para tablet na loja, controle remoto da tela, respostas
rápidas pelo aviso (boa candidata para depois da etapa 1) e celulares sem os serviços do Google.

## Perguntas para você

Nenhuma trava a etapa 0. A recomendação vale se você não disser o contrário.

1. **Prioridade.** Recomendo começar a etapa 0 depois que a câmera e a tela do desktop estiverem
   estáveis na v0.27, porque o Android usa a mesma mídia.
2. ~~Firebase para os avisos?~~ **Decidido: sim** (21/12). O projeto já existe no console.
3. **Câmera do celular em 1080p30 por padrão,** com opção de subir? Recomendo sim, mesmo com a regra
   de qualidade máxima do desktop.
4. **Arrastar o app dos recentes mantém a chamada?** Recomendo sim.
5. **Quais outros celulares o grupo usa?** O seu é um Galaxy S23 Ultra. Falta um Xiaomi ou Motorola,
   e um intermediário, para as metas valerem para todo mundo.

## Issues sugeridas

Para criar em `issues/` depois da triagem:

1. Etapa 0: protótipos e ADR.
2. Servidor: aparelhos, push e leitura sincronizada (e o desktop usando a leitura).
3. Servidor: estado de voz por aparelho.
4. Projeto `android/`, `crates/mobile` e o CI.
5. Entrada, conversas, servidores e amigos.
6. Avisos no celular.
7. `crates/voice` tirado do desktop, sem mudança para quem usa.
8. Nexus: perceber a queda sozinho e voltar rápido ao trocar de rede.
9. Chamadas no Android.
10. Nexus: `escolhe_cameras` e H.264 do Android; assistir à tela e às câmeras.
11. A câmera do celular.
12. ~~A tela do celular.~~ Fora do plano.
13. APK assinado na release e a atualização pelo app.

## Fontes

- Chamadas: [Core-Telecom](https://developer.android.com/develop/connectivity/telecom/selfManaged),
  [tipos de serviço em primeiro plano](https://developer.android.com/develop/background-work/services/fgs/service-types),
  [início em segundo plano](https://developer.android.com/develop/background-work/services/fgs/restrictions-bg-start),
  [tela cheia no bloqueio](https://source.android.com/docs/core/permissions/fsi-limits)
- Android 17: [mudanças](https://developer.android.com/about/versions/17/behavior-changes-17) e
  [áudio em segundo plano](https://developer.android.com/about/versions/17/changes/bg-audio),
  [rede local](https://developer.android.com/privacy-and-security/local-network-permission)
- Push: [prioridade no FCM](https://firebase.google.com/docs/cloud-messaging/android-message-priority)
- Distribuição: [verificação de desenvolvedor](https://developer.android.com/developer-verification),
  [perguntas frequentes](https://developer.android.com/developer-verification/guides/faq),
  [conta limitada](https://developer.android.com/developer-verification/guides/limited-distribution),
  [as 24 h de espera](https://www.androidauthority.com/how-to-bypass-android-developer-verification-sideloading-rules-3718002/),
  [testes da Play Store](https://support.google.com/googleplay/android-developer/answer/14151465)
- Ponte Rust e Kotlin: [UniFFI](https://github.com/mozilla/uniffi-rs)
