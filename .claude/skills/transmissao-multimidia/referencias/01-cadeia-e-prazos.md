# 01. A cadeia e os prazos

Conteúdo: a cadeia · quatro famílias · orçamento · quanto pesa · filas · relógio e sincronia · empurrar ou puxar.

## A cadeia

Tudo que transmite som ou imagem faz os mesmos passos. Saber em qual deles está o problema já é metade da resposta.

```
captura → limpeza → codificação → pacotes → rede → fila de chegada → decodificação → mistura → saída
 (tela,    (eco,      (Opus,       (RTP,     (UDP,   (absorve a       (GPU ou CPU)    (vozes,   (caixa,
  câmera,   ruído,     H.264…)      ~1200 B)  SFU)    variação)                        cursor)   monitor)
  mic)      escala,                                        │
            cor)            ◄── volta: perdas, atraso, banda, pedido de quadro-chave ──┘
```

A linha de volta é o que separa tempo real de um arquivo: quem envia **muda o que envia** conforme o que chega.

## Quatro famílias

| Família | Prazo de ponta a ponta | O que se sacrifica | Transporte típico | Exemplos |
|---|---|---|---|---|
| **Controle** (jogo, computador remoto) | o menor possível, até ~100 ms contando a volta | qualidade da imagem | UDP próprio ou WebRTC, sem fila de vídeo | Parsec, Moonlight, GeForce NOW |
| **Conversa** | até 150 ms quase não se nota; 400 ms é o teto de projeto [norma: ITU-T G.114] | um pouco de som e imagem | RTP e WebRTC, por SFU | Discord, Zoom, Meet |
| **Ao vivo para muitos** | 2 a 30 s | tempo | HLS ou DASH por CDN | Twitch, YouTube |
| **Arquivo e vídeo gravado** | nenhum | tempo | HTTP sobre TCP ou QUIC, P2P | anexos, Netflix, BitTorrent |

O erro mais caro é usar a ferramenta de uma família na outra: HLS para conversa, WebRTC para milhões, UDP sem garantia
para arquivo.

**Quanto atraso atrapalha.** Num estudo com 68 jogadores de CS:GO, cortar 100 ms de um total de 125 ms subiu a
precisão em 6 pontos quando o atraso era **local** (mouse, máquina, monitor) e em 2 quando era de rede. [estudo:
Claypool, 2021] No controle remoto **todo** o atraso é sentido como local, porque a mão espera a imagem. Por isso o
prazo é mais duro que o de um jogo online comum.

## Orçamento

Escreva a sua linha antes de otimizar. Exemplo para tela a 60 quadros:

| Etapa | Bom | Comum sem cuidado | O que faz crescer |
|---|---|---|---|
| Captura | 0 a 2 ms | 8 a 17 ms | perguntar por quadro novo num relógio, em vez de ser avisado |
| Cor e escala | < 1 ms na GPU | 5 a 15 ms | descer o quadro para a memória e subir de novo |
| Codificar | 3 a 9 ms | 30 a 600 ms | B-frames, análise adiante, duas passadas, codificar na CPU |
| Mandar o quadro | tamanho ÷ banda | igual | quadro-chave grande numa subida estreita |
| Rede, um sentido | metade do RTT | + fila | rota, Wi-Fi, bufferbloat |
| Fila de chegada | 0 (controle) | 50 a 200 ms | suavização feita para vídeo de câmera |
| Decodificar | 2 a 6 ms | 15 ms ou mais | decodificador que segura quadro para reordenar |
| Mostrar | meio quadro a um quadro | 2 a 3 quadros | sincronia vertical, fila do compositor |

[prática, com captura, codificação e decodificação conferidas nas medições do Call]

**Mandar o quadro também custa tempo.** Um quadro médio de 1080p60 a 6,2 Mbps tem ~13 kB. Um quadro-chave dez vezes
maior, numa subida de 10 Mbps, leva ~104 ms só para sair. [conta] É a explicação mais comum do soluço periódico.

Para voz, a conta de boca a ouvido está no capítulo 09 da `fundamentos-de-rede`.

## Quanto pesa

| Sinal | Sem comprimir | Comprimido, uso comum | Redução |
|---|---|---|---|
| Voz mono, 48 kHz, 16 bits | 768 kbps | 32 a 64 kbps | 12 a 24 vezes |
| Som estéreo, 48 kHz, 16 bits | 1,5 Mbps | 128 kbps | 12 vezes |
| 1080p60, 4:2:0, 8 bits | 1,5 Gbps | 6 a 20 Mbps | 75 a 250 vezes |
| 4K60, 4:2:0, 8 bits | 6 Gbps | 25 a 50 Mbps | 120 a 240 vezes |
| 4K60 em BGRA (como a tela é capturada) | 16 Gbps | | |

[conta] Fórmula: `largura × altura × bits por pixel × quadros`. Em 4:2:0 de 8 bits são 12 bits por pixel; em BGRA, 32.

A última linha explica por que o quadro deve **ficar na placa de vídeo**: 16 Gbps são 2 GB/s, e cada cópia para a
memória repete esse custo.

## Filas

Toda etapa troca trabalho com a seguinte por uma fila. Para cada uma, responda por escrito:

1. Qual o **tamanho máximo**, em tempo e não em itens?
2. **Quem sai** quando enche? O mais velho (vídeo, posição do mouse), nenhum (clique, arquivo) ou uma aceleração (voz)?
3. **Como ela volta ao normal** depois de um pico? Fila que enche uma vez e nunca esvazia vira atraso fixo.
4. Alguém **mede** a profundidade dela?

A terceira é a mais esquecida: um engasgo de 200 ms na rede pode deixar todo o resto da chamada 200 ms atrasado.

## Relógio e sincronia

- Cada máquina e cada placa de som tem o próprio relógio. Uma placa a 48.003 Hz e outra a 47.998 Hz divergem 0,1 ms
  por segundo: 6 ms por minuto. [conta] Quem recebe precisa esticar ou encolher o som aos poucos, ou a fila enche ou
  seca.
- **Som manda, imagem segue.** O ouvido percebe um corte de milissegundos; o olho perdoa um quadro repetido.
- Para alinhar os dois, é preciso um tempo comum: no RTP, o *Sender Report* liga o carimbo de cada faixa à hora do
  emissor. [norma: RFC 3550]
- **Limites de sincronia** (som em relação à imagem):

| Quem diz | Som adiantado | Som atrasado |
|---|---|---|
| ITU-R BT.1359, percebe-se | 45 ms | 125 ms |
| ITU-R BT.1359, aceitável | 90 ms | 185 ms |
| ATSC IS-191 | 15 ms | 45 ms |
| EBU R37 | 40 ms | 60 ms |

  Som atrasado incomoda menos porque é assim na natureza: o som viaja mais devagar que a luz.
- **Escolha consciente:** o Discord sincroniza o som e a imagem da transmissão, mas **não** sincroniza a transmissão
  com a conversa por voz. [produto] Sincronizar tudo faria a conversa esperar o vídeo.

## Empurrar ou puxar

| | Empurrar (o emissor manda) | Puxar (o receptor pede) |
|---|---|---|
| Atraso | mínimo | ao menos uma ida e volta |
| Quem controla a taxa | o emissor, com retorno | o receptor, escolhendo o que baixar |
| Escala | servidor com estado por pessoa | cache e CDN comuns |
| Exemplos | WebRTC, SRT, RTMP | HLS, DASH, VNC clássico |

O VNC é um caso instrutivo: o servidor só manda atualização **depois que o cliente pede**. [norma: RFC 6143] Nunca
afoga um cliente lento, e fica preso a uma ida e volta por atualização. Com 100 ms de RTT e um pedido por vez, são no
máximo 10 atualizações por segundo. [conta]

Fontes: [bibliografia.md](bibliografia.md), N1, N14, N20, N21, A1, P2.
