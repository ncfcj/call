# 02. Áudio

Conteúdo: o sinal · codecs · Opus na prática · ordem do tratamento · eco · ruído, volume e limiar · fila de chegada ·
perda · mistura · som do computador.

## O sinal

- **Amostragem:** 48 kHz é o padrão de voz e vídeo. Guarda até 24 kHz; o ouvido vai até ~20 kHz. Trabalhe em 48 kHz do
  começo ao fim e converta só na borda.
- **Banda:** estreita (até 4 kHz, telefone), larga (8 kHz), super larga (12 a 16 kHz), cheia (20 kHz). Passar de
  estreita para larga muda a inteligibilidade; de larga para cheia, a naturalidade.
- **Nível:** meça em dBFS, em que 0 é o máximo digital. Fala costuma ficar entre -30 e -12. Passar de 0 corta a onda e distorce.
- **Quadro:** 20 ms é o equilíbrio. Menor reduz o atraso e aumenta o peso dos cabeçalhos; acima de 20 ms só compensa
  em taxa muito baixa. [prática: Xiph]

## Codecs

| Codec | Bom em | Cuidado |
|---|---|---|
| **Opus** | tudo: voz e música, 6 a 510 kbps, 2,5 a 60 ms, livre de royalties | a escolha padrão. [norma: RFC 6716] |
| AAC-LC, HE-AAC | vídeo gravado e ao vivo, compatível com tudo | atraso alto para conversa; tem licença |
| G.711, G.722 | telefonia | 64 kbps para qualidade de telefone ou pouco mais |
| Satin (Microsoft) | voz super larga desde 6 kbps, música desde 17 kbps | fechado. [produto] |
| MLow (Meta) | nota 3,9 contra 1,89 do Opus a 6 kbps, com 10% menos conta | feito para rede muito ruim. [produto] |
| FLAC, PCM | guardar sem perda | não é para chamada |
| Codecs neurais (Lyra, EnCodec e outros) | 1 a 6 kbps | custo de CPU, artefatos fora da fala. [prática] |

**Lição:** os gigantes fizeram codec próprio para funcionar em 6 kbps, no 2G e em celular barato. Acima de ~24 kbps a
vantagem some, e o Opus basta.

## Opus na prática

| Uso | Taxa | |
|---|---|---|
| Voz, banda cheia, mono | 24 kbps ou mais | 16 kbps é o mínimo para banda cheia em voz |
| Voz com folga para perda e música ao fundo | 32 a 64 kbps | |
| Som de jogo ou música, estéreo | 96 a 128 kbps | 128 é "praticamente transparente" |

[prática: Xiph]

- **Dois motores.** SILK (voz, taxa baixa) e CELT (música, atraso baixo), e um híbrido. O codificador escolhe; troca
  de modo no meio tem custo, então o desenho de redundância precisa considerar isso. O Call mediu: cópia em SILK **não
  recupera** quadro depois de CELT. [nosso]
- **VBR** na rede comum; CBR quando o tamanho do pacote não pode revelar o que é dito.
- **DTX** deixa de mandar no silêncio. O Discord não manda nada no silêncio, e o servidor reescreve a sequência para
  ninguém confundir silêncio com perda. [produto]
- **Complexidade** alta custa pouco num PC e muito num celular.

**Novo no Opus 1.6** (15/12/2025) [produto]:
- **DRED:** redundância profunda por rede neural. Cada pacote leva até ~1 s de passado, e cada cópia custa ~1/50 da
  taxa normal. A versão 1.6 **não entende** o DRED da 1.5. Ainda é rascunho (`draft-ietf-mlcodec-opus-dred-07`, em
  última chamada do grupo em 08/2026). [rascunho]
- **Extensão de banda:** voz larga soa cheia no receptor, com complexidade de decodificação 4 ou mais, só para SILK em
  banda larga. A 9 kbps empata com o Opus 1.4 a 18.
- **Opus HD** (96 kHz) existe e é experimental. Não melhora chamada.
- Tudo isso vive na `libopus` em C. Implementação alternativa pode não ter: confira.

## A ordem do tratamento

```
microfone → passa-altas → cancelar eco → reduzir ruído → ajustar volume → limiar / detector de voz → codificar
                              ▲
        referência: exatamente o que vai para a caixa de som, depois da mistura e do volume
```

- **Eco antes do ruído.** O cancelador supõe que o microfone é uma versão linear do que foi tocado. Um redutor de
  ruído antes dele quebra essa relação. [prática]
- **Um só de cada.** Dois redutores ou dois controles de volume em série brigam: "aprimoramentos" do Windows, do
  driver, do fone e do app.
- Música, instrumento e som de jogo pedem o tratamento **desligado**. O W3C separa as dicas `speech` e `music` por
  esse motivo. [norma]

## Eco

**Por que existe:** a caixa toca a voz do outro, o microfone pega, e **o outro** ouve a si mesmo atrasado. Quem se
queixa do eco quase nunca é quem o causa.

Para o cancelador funcionar:
1. A referência é a mistura **final**, com todos, o som da tela e os avisos.
2. A referência chega **antes** ou junto do microfone. [produto: aec3]
3. O atraso entre as duas é estável. O AEC3 estima o atraso, mas perde o ajuste a cada salto: troca de dispositivo,
   buffer que muda, Bluetooth.
4. Os dois lados estão na mesma taxa, em blocos de 10 ms.
5. Nada satura: caixa distorcida não é linear, e o eco dela não sai.

**Som da tela com eco:** capturar o som do computador inteiro captura também a voz dos outros e a devolve. Capture só
o processo compartilhado, ou exclua o próprio app.

## Ruído, volume e limiar

| Técnica | Vantagem | Cuidado |
|---|---|---|
| Supressão clássica (WebRTC) | leve | sobra ruído que muda rápido, como teclado |
| RNNoise | leve, aberto, tira teclado | às vezes come sílaba |
| Redes maiores (DeepFilterNet, Krisp) | a melhor limpeza | CPU, e licença no caso do Krisp |
| Limiar (*noise gate*) | simples | corta começo de palavra se abre devagar |
| Detector de voz | acerta mais que o limiar | mais um modelo para rodar |

[prática]

- **Limiar bem feito** guarda alguns quadros antes de abrir (*pré-rolagem*) e segura 200 a 400 ms antes de fechar.
- **Volume automático** sobe devagar e desce rápido. Ligado sobre silêncio, ele amplifica o ruído da sala.

## A fila de chegada (*jitter buffer*)

Os pacotes saem a cada 20 ms e chegam em intervalos irregulares. A fila troca atraso por continuidade.

| Desenho | Como age | Preço |
|---|---|---|
| **Fixa** | espera sempre o mesmo, por exemplo 60 ms | atraso à toa em rede boa, falha em rede ruim |
| **Adaptativa** | segue a variação medida | mais código, e precisa mudar a velocidade do som |

O **NetEq**, do WebRTC, é a referência. A cada 10 ms escolhe: tocar normal, **acelerar** (a fila está grande),
**esticar** (está pequena), **disfarçar** (faltou pacote), **emendar** (voltou depois da falha) ou fazer **ruído de
conforto** (silêncio). [produto] Acelerar e esticar mexem no tempo sem mexer no tom, e também absorvem a diferença
entre relógios.

Quem usa fila fixa precisa, no mínimo, de uma forma de **voltar** ao tamanho certo depois de um pico. O jeito barato é
encurtar no silêncio.

## Perda

Da mais barata para a mais cara:

| Defesa | Cobre | Custo |
|---|---|---|
| **Disfarce** (PLC) | um ou dois pacotes isolados | nada na rede |
| **FEC dentro do Opus** (LBRR) | um pacote | ~2/3 da taxa em cópia, e **só com SILK** |
| **Cópia do quadro anterior** (RED, RFC 2198) | uma ou mais perdas seguidas, em qualquer modo | uma cópia inteira ou reduzida por quadro |
| **DRED** | rajada de até ~1 s | ~32 kbps no estudo original, mais CPU [estudo] |
| **Reenvio** | tudo, se der tempo | uma ida e volta |

- **O FEC interno decepciona.** Num teste com 20% de perda, o som inventado foi de 20% sem FEC para 18% com FEC. Com
  uma cópia (RED) caiu para 4%; com duas, para 0,7%. [terceiro: webrtcHacks]
- A RFC 8854 recomenda o FEC interno para uma perda, RED com cópias reduzidas para várias, e desaconselha fluxo de FEC
  separado para áudio. [norma]
- LBRR ganha em falhas curtas, DRED em longas: combinam. [estudo: Valin, 2022]
- **Mais cópia em rede congestionada piora a perda.** Descubra a causa antes ([09](09-problemas-e-solucoes.md)).

## Mistura

- Some em ponto flutuante e trate o pico no fim com um **limitador** suave. Cortar em ±1 (*clamp*) distorce quando
  duas pessoas falam alto.
- Volume por pessoa se aplica **antes** da soma; volume geral, depois. Curva em dB: metade do botão não é metade do
  volume percebido.
- Som em estéreo da tela e voz no centro ajudam a separar as duas.
- Rampa de 5 a 10 ms em todo liga e desliga evita o estalo.

## O som do computador

- **Windows:** o *loopback* do WASAPI pega a saída inteira; desde o Windows 10 2004 dá para pegar **um processo e os
  filhos dele**. O Discord captura assim, porque o jogo e o navegador tocam por processos filhos. [produto]
- **Redução automática:** o Windows abaixa os outros sons quando um app se declara de comunicação. O Discord evita
  isso com o motor nativo. [produto]
- **Bluetooth:** abrir o microfone do fone costuma derrubar o som para o perfil de chamada, com qualidade de telefone.
  Sugira outro microfone. [prática]

Fontes: [bibliografia.md](bibliografia.md), N4, N6, N7, N19, A3, P1, P2, P8, P9, P33 a P37.
