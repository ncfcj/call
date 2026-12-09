# Clipes de áudio: salvar os últimos segundos da chamada

Status: needs-triage
Prioridade: baixa (22; nem urgente nem importante) — opcional e desligado por padrão
Depende de: nada. Mexe no patch do `AdmProxy` em `vendor/`, o mesmo da porta do microfone.

## Objetivo

- **Ligar:** uma opção nas Configurações, **desligada por padrão**: "Clipes de áudio".
- **Gravar:** ligada, o app guarda na memória os últimos segundos da chamada, num buffer
  circular. Nada vai para o disco até a pessoa pedir.
- **Salvar:** um botão "Salvar clipe" no painel da chamada, e uma tecla global opcional, grava
  esses segundos num arquivo de áudio no computador. O arquivo traz o que a pessoa ouviu (os
  outros) e, se ela quiser, a própria voz.
- **Sem servidor:** nada é enviado ao servidor nem ao LiveKit. O clipe é só um arquivo local.

## É possível? Sim, com pouco código

O app usa o áudio da plataforma (o ADM do WebRTC) para captar o microfone e tocar a saída. O
`AdmProxy` do patch em `vendor/webrtc-sys` já fica entre o ADM e o WebRTC: é o `GatedTransport`
da porta do microfone (`include/livekit/adm_proxy.h`).

Ele vê os dois fluxos de que um clipe precisa, em quadros de 10 ms:

- **O que eu disse:** o `RecordedDataIsAvailable` recebe o microfone, logo depois da porta.
- **O que eu ouvi:** o `NeedMorePlayData` recebe a saída já mixada, com o volume de cada pessoa
  aplicado, exatamente o que vai para o fone.

Bastam duas "tomadas" nesses pontos, que copiam o quadro para um buffer circular quando a opção
está ligada. A saída mixada dispensa abrir um leitor por pessoa.

**Alternativa descartada:** um `NativeAudioStream` (do `libwebrtc`) por faixa remota. Ela daria
uma faixa por pessoa, mas custa um sink, um reamostrador e uma fila por participante, e ainda
precisaria mixar tudo no app. Fica para uma versão com faixas separadas, se um dia fizer sentido.

## Impacto na performance (estimativa, a confirmar com medição)

A referência é a medição da 4e na v0.1.0: numa chamada, **0,26% de CPU e 134 MB de memória**.

| Recurso | Opção desligada | Opção ligada (30 s de buffer) |
| --- | --- | --- |
| CPU na chamada | Nenhum: a tomada só lê uma flag atômica por quadro | Cópia de ~290 KB/s (100 quadros por segundo em cada fluxo), bem abaixo de 0,1% de um núcleo |
| Memória | Zero: o buffer não existe | ~8,6 MB, ou +6% sobre os 134 MB: 2,9 MB do microfone (48 kHz mono, 16 bits) e 5,8 MB da saída (48 kHz estéreo) |
| Memória com 60 s | — | ~17 MB |
| Salvar um clipe | — | Mixar e gravar alguns MB numa thread separada, na casa de milissegundos e fora da thread de áudio |
| Disco por clipe | — | WAV de 30 s em estéreo: ~5,8 MB. Opus fica para depois (ver "Fora do escopo") |

**O risco real não é a quantidade de trabalho, é onde ele roda.** As tomadas ficam na thread de
áudio de tempo real do WebRTC. Ali não pode haver:

- alocação de memória;
- `Mutex` disputado;
- log ou E/S.

Se houver, o áudio picota para todo mundo na chamada. Por isso:

- **Buffer pré-alocado e sem trava:** o buffer é criado ao ligar a opção, com um produtor por
  fluxo e um único consumidor, que é quem salva. O `rtrb`, que o `libwebrtc` já usa, serve, e
  não há dependência nova.
- **Salvar fora da thread de áudio:** o salvamento copia o conteúdo do buffer numa thread
  normal.
- **Opção desligada:** a tomada lê só uma flag atômica e retorna.

**Medição obrigatória antes de liberar** (`scripts/medir.ps1`, cenário "chamada", 60 s):

- opção desligada: CPU e memória iguais aos da 4e, dentro do ruído;
- opção ligada: CPU com no máximo +0,5 ponto e memória com no máximo +20 MB;
- um teste de 30 minutos em chamada com a opção ligada, sem picotes perceptíveis, junto do teste
  de aceite da 5c.

## Escopo inicial

- **Configurações, aba Áudio:**
  - "Clipes de áudio" (desligado por padrão);
  - duração: 15, 30 ou 60 s, com 30 s de padrão;
  - "Incluir minha voz" (ligado);
  - uma tecla global de atalho, opcional, que reaproveita o `ptt.rs`.
- **Onde salva:** `Música\Call\Clipes`, ou outra pasta escolhida. O nome do arquivo leva a data,
  a hora e o canal, por exemplo `2026-12-01 21-14-03 Geral.wav`.
- **Formato:** WAV de 16 bits a 48 kHz, em estéreo. O cabeçalho é escrito à mão (44 bytes), sem
  crate novo.
- **Mixagem ao salvar:** a saída, mais a voz própria se a opção estiver ligada, com um limitador
  simples contra estouro.
- **Aviso aos outros:** quem tem a opção ligada aparece com uma marca "gravando clipes" ao lado do
  nome na voz, para todos.
  - Vai no estado de voz que o client já manda (`VoiceStateUpdate`), com um campo `clips` e
    `serde(default)`, para os clients antigos ignorarem.
  - Ligar a opção fora de uma chamada não avisa ninguém. Ao entrar na voz, o aviso vai junto.
- **Patch no vendor:**
  - as duas tomadas no `GatedTransport`;
  - uma função `set_clip_buffer(...)` / `take_clip()` reexportada pelo `libwebrtc`, como o
    `set_capture_gated`;
  - um `clipes-de-audio.patch` novo em `vendor/`, documentado no `vendor/README.md`.

## Fora do escopo

- Gravar a chamada inteira até apertar "parar". Seria outra opção, gravando aos poucos no disco
  numa thread própria; fica para depois.
- Uma faixa por pessoa.
- Formato comprimido (Opus ou MP3).
- Cortar ou editar o clipe no app.
- Enviar o clipe no chat.
- Clipes na web (congelada).

## Pontos de atenção

- **Consentimento:** gravar pessoas sem que saibam é delicado.
  - O aviso "gravando clipes" para todos na chamada é obrigatório nesta spec, não é enfeite.
  - O texto da opção explica que os outros verão o aviso.
  - O que a lei permite (LGPD e gravação de conversa) não é decidido aqui. Se o produto for usado
    por terceiros, isso precisa de uma revisão jurídica antes de liberar.
- **Microfone sem tratamento:** a tomada do microfone pega o áudio antes do processamento do
  WebRTC (cancelamento de eco e supressão de ruído). Quem usa caixa de som, e não fone, terá a voz
  dos outros duplicada no clipe.
  - A primeira issue verifica se dá para tomar o microfone depois do processamento.
  - Se não der, a opção "Incluir minha voz" avisa: "melhor com fone".
- **Taxas diferentes:** captura e saída podem ter taxas de amostragem e números de canais
  diferentes, conforme o dispositivo. A tomada guarda o formato junto, e o salvamento converte
  para 48 kHz estéreo.
- **Troca de dispositivo no meio da chamada:** o formato pode mudar. O buffer recomeça, sem
  travar.
- **Mudo e sem som:**
  - com a porta do microfone fechada (mudo), nada da sua voz entra no buffer;
  - com "sem som" (deaf), a saída é silêncio, e o buffer guarda silêncio.

## Plano de testes

- **Unidade, no desktop:**
  - o buffer circular guarda só os últimos N segundos e descarta o resto;
  - o cabeçalho WAV fica certo (o tamanho, a taxa e os canais batem com o arquivo);
  - a mixagem com o limitador não estoura;
  - a conversão de 44,1 kHz mono para 48 kHz estéreo funciona.
- **Proto:** um `VoiceStateUpdate` sem `clips`, vindo de client antigo, é lido como `false`.
- **Servidor:** o campo `clips` chega aos outros no `VOICE_STATE_UPDATE`.
- **Medição:** `scripts/medir.ps1`, com a opção desligada e ligada, e o resultado anotado na issue.
- **Script `scripts/teste-desktop-clipes.ps1`:**
  - com a opção desligada, o botão não aparece e nada é gravado;
  - ligada, a marca aparece para a outra conta;
  - "Salvar clipe" gera o WAV na pasta, com a duração certa e as duas vozes;
  - no mudo, a própria voz não entra;
  - o áudio da chamada não picota.

## Issues (a quebrar depois da triagem)

1. Investigação curta no vendor: as duas tomadas no `GatedTransport`, gravando um WAV fixo, mais
   a medição com e sem elas. Inclui verificar se dá para tomar o microfone depois do
   processamento. O resultado decide se a feature segue.
2. Desktop: buffer circular, a opção nas Configurações, salvar o WAV, o botão e a tecla.
3. Proto, servidor e desktop: o aviso "gravando clipes" para os outros na voz.
