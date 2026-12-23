# 07. Desempenho, filas e congestionamento

Conteúdo: vocabulário · as contas · filas · bufferbloat · controle de congestionamento · justiça · ECN e L4S · jitter · medir direito.

Controle de taxa de **vídeo ao vivo** (GCC, SCReAM, camadas, FEC): skill `udp-tela-em-tempo-real`.

## Vocabulário

| Termo | É | Não é |
|---|---|---|
| **Banda** | capacidade do enlace | velocidade com que o dado viaja |
| **Vazão** (*throughput*) | o que passa de fato | a banda contratada |
| **Vazão útil** (*goodput*) | só o dado da aplicação, sem cabeçalho nem reenvio | a vazão |
| **RTT** | ida e volta, inclui a fila e o tempo do outro lado | duas vezes a ida |
| **Jitter** | variação do atraso | atraso alto |
| **Perda** | pacotes que não chegaram | pacotes que chegaram tarde (mas para tempo real dá no mesmo) |

Mbps é megabit; MB/s é megabyte: divida por 8.

## As contas

**1. Produto banda × atraso (BDP):** quanto cabe "no cano".
`BDP = banda × RTT`. 500 Mbps com 20 ms = 1,25 MB. É a janela mínima para encher o enlace. [conta]

**2. Teto por janela:** `vazão ≤ janela ÷ RTT`.

**3. Teto do TCP por perda** [estudo: Mathis et al., 1997]:
`vazão ≈ (MSS ÷ RTT) × C ÷ √p`, com C perto de 0,93 (com ACK atrasado). Para MSS de 1460:

| Perda | RTT 10 ms | RTT 20 ms | RTT 100 ms |
|---|---|---|---|
| 0,01% | 109 Mbps | 54 Mbps | 10,9 Mbps |
| 0,1% | 34 Mbps | 17 Mbps | 3,4 Mbps |
| 1% | 10,9 Mbps | 5,4 Mbps | 1,1 Mbps |

Vale para Reno, perda leve e aleatória, conexão longa. O CUBIC vai um pouco melhor, e o BBR tolera bem mais. Serve para ordem de
grandeza: **1% de perda numa rota longa destrói TCP**, com qualquer plano.

**4. Tempo de fila:** `bytes na fila × 8 ÷ taxa de saída`. 1 MB a 20 Mbps = 400 ms.

**5. Tempo de transferência curta:** domina o RTT, não a banda. Com janela inicial de 10 segmentos (~14,6 kB) [norma: RFC 6928]
dobrando por RTT, 100 kB levam cerca de 3 RTTs depois de abrir a conexão. Em 100 ms, 300 ms, com 50 ou 500 Mbps.

**6. Pacotes por segundo:** `taxa ÷ (8 × bytes)`. 25 Mbps em pacotes de 1200 bytes = ~2.600 por segundo. O limite de um roteador
barato costuma ser pacote por segundo, não Mbps.

**7. Chance de um quadro chegar inteiro:** `(1 - p)^n`. Quadro de 90 pacotes com 0,1% de perda: 8,6% dos quadros têm falha. Com
1%: 60%. [conta] É por isso que perda "pequena" destrói vídeo.

**8. Lei de Little:** `itens no sistema = taxa de chegada × tempo de permanência`. Serve para fila de rede, de tarefa e de conexão.

## Filas

Na fila mais simples (M/M/1), o tempo total é `serviço ÷ (1 - uso)`: [livro: Kleinrock]

| Uso | Tempo em relação ao vazio |
|---|---|
| 50% | 2× |
| 80% | 5× |
| 90% | 10× |
| 95% | 20× |

Tráfego real vem em rajada e é **pior** que isso. Não planeje enlace nem servidor de tempo real acima de ~70% no pico. [prática]

**Fila boa e fila ruim.** A boa absorve a rajada e some em 1 RTT. A ruim fica: não aumenta a vazão, só soma atraso. [norma: RFC 8289]

## Bufferbloat

Aparelhos com memória demais guardam em vez de descartar. O TCP clássico só freia com perda, então enche o buffer inteiro antes de
frear. Resultado: rede "sem perda" e com centenas de milissegundos de atraso. [artigo: Gettys e Nichols, 2011]

**Onde:** na entrada do **gargalo**. Em casa, quase sempre no **upload do modem** ou no **Wi-Fi**.

**Teste:** ping em `1.1.1.1` parado; depois com upload cheio; depois com download cheio. Subiu mais de 30 ms? Há bufferbloat. Mais de
100? É sério. [prática]

**Remédios, em ordem:**

1. **SQM no roteador:** CAKE ou fq_codel. O limite precisa ficar **um pouco abaixo** da taxa real (90 a 95%), para a fila se formar no
   roteador, que sabe cuidar dela, e não no modem. [estudo: Piece of CAKE]
2. Sem SQM no roteador, limitar o programa que enche a rede (backup, sincronização) a 50 a 70% do upload, ou agendar.
3. Trocar o Wi-Fi por cabo.

**Plano maior resolve?** Em geral, não: o backup enche o plano novo também. Compre banda só se o uso normal passa de 70% do upload.

**Tamanho da fila:** `(ping sob carga - ping parado) × upload ÷ 8`. 388 ms a 20 Mbps ≈ 1 MB, típico. Deu muitos MB? Suspeite do Wi-Fi ou de upload real menor.

| Fila | Como decide | Padrões |
|---|---|---|
| Descarte no fim (*drop-tail*) | só quando enche | o comum em caixa barata |
| **CoDel** | tempo **de permanência** acima do alvo por um intervalo | alvo 5 ms, intervalo 100 ms [RFC 8289] |
| **FQ-CoDel** | uma fila por fluxo, e CoDel em cada; fluxo leve passa na frente | 1024 filas [RFC 8290] |
| **CAKE** | limita a taxa, e divide por aparelho, mesmo atrás de NAT | alternativa mais simples de ajustar em casa |

A fila por fluxo é o que faz a voz não sofrer com o download do vizinho de mesa.

## Controle de congestionamento

O gargalo é compartilhado e ninguém diz qual é a taxa justa. Cada emissor sonda e reage.

**Fases do TCP clássico** [norma: RFC 5681]: partida lenta (dobra por RTT) até a perda ou um limite; depois, soma ~1 segmento por RTT;
na perda, corta. Somar devagar e cortar multiplicando é o que leva vários fluxos a dividir por igual.

| Algoritmo | Sinal | Na perda | Nota |
|---|---|---|---|
| Reno | perda | corta para 0,5 | a referência |
| **CUBIC** | perda | corta para 0,7; volta por curva cúbica do **tempo** | padrão em Linux, Windows e Apple [RFC 9438] |
| **BBR** (v3) | modelo: maior taxa entregue e menor RTT | tolera ~2% de perda por volta | rascunho experimental, rev. 07 de 11/2026 |
| LEDBAT | aumento de atraso (alvo de até 100 ms) | cede | para fundo: atualização, backup [RFC 6817] |
| DCTCP e Prague | proporção de marcas ECN | corta na medida | rede controlada, ou L4S |

- **Partida lenta estoura o buffer** no fim. O HyStart++ sai antes. [norma: RFC 9406]
- **BBR** ganha em rota longa com perda aleatória e em buffer curto; a primeira versão era injusta com CUBIC em alguns casos. Troque só com
  medição antes e depois. Só afeta **quem envia**.
- **Quem decide é o emissor.** Trocar o algoritmo no cliente não acelera download.
- **Conexão ociosa** perde a janela no Linux (`tcp_slow_start_after_idle = 1`), e o próximo envio recomeça devagar.

**Várias conexões** ganham fatia maior: 4 fluxos contra 1 levam 80%. É como teste de velocidade e navegador antigo fazem. Educado? Não.
Comparar um `iperf3` de 1 fluxo com um teste de 8 fluxos engana.

## Dois fluxos no mesmo gargalo

- **RTT menor vence** entre fluxos Reno. CUBIC atenua.
- **Fluxo que reage a atraso perde** para fluxo que só reage a perda, em fila única: ele cede, o outro enche. É o drama da mídia em
  tempo real ao lado de um download. Remédio de verdade: fila por fluxo no gargalo.
- **UDP sem controle** esmaga todos e a si mesmo. Num enlace saturado, mandar mais só cria perda: *colapso por congestionamento*.

## ECN e L4S

- **ECN:** o roteador **marca** em vez de descartar. O receptor avisa, e o emissor freia sem perder nada. [norma: RFC 3168] No Linux, o
  padrão é aceitar quando o outro pede (`tcp_ecn = 2`).
- **L4S:** marca cedo e muito, com emissor que reage na proporção, e fila separada para quem não fala L4S. Meta: menos de 1 ms de fila em
  média e uns 2 ms no p99. [norma: RFC 9330] Usa o código ECT(1). Precisa do **gargalo** e das **duas pontas**. Não conte com ele hoje.

## Jitter

Fontes: fila que varia, Wi-Fi, agendamento do PON e do rádio, troca de rota, e **o próprio computador** (escalonador, coleta de lixo,
economia de energia).

- O receptor compensa com um **buffer de jitter**: troca atraso fixo por ausência de buracos. Tamanho certo ≈ percentil alto do atraso
  recente, não a média.
- O RTP define jitter como média móvel com peso 1/16. [norma: RFC 3550] É suave: **esconde pico**. Guarde também a maior pausa.

## Medir direito

1. **Sob carga e parado.** O valor que importa é o atraso com a rede em uso. A IETF chama de *responsividade* (rascunho rev. 09, 07/2026), em
   idas e voltas por minuto.
2. **Percentis:** p50, p95, p99 e o máximo. Nunca só a média.
3. **Tempo suficiente:** defeito periódico de 60 s não aparece em teste de 10 s.
4. **Um fluxo e vários,** nos dois sentidos.
5. **Do lado certo:** a partir do servidor real, não de um servidor de teste ao lado do provedor.
6. **Separe os trechos:** PC ao gateway, gateway ao provedor, provedor ao destino (capítulo 11).
7. **Uma mudança por vez,** com o mesmo teste antes e depois, na mesma hora do dia.

Fontes: [bibliografia.md](bibliografia.md), itens L1, L6, A3 a A9, N14, N19 a N22, N34.
