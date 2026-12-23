---
name: fundamentos-de-computacao
description: Fundamentos de CPU, RAM, cache, barramentos, GPU, SSD, sistema operacional e algoritmos. Consultar antes de decidir ou revisar qualquer coisa de desempenho, memória, concorrência, disco ou vídeo.
---

# Fundamentos de computação

Base técnica para decidir com conta e medida, em qualquer linguagem e em qualquer projeto. Pesquisa
de 23/12/2026. Os princípios duram; os números mudam a cada geração de hardware, então confira a
fonte ou meça antes de decidir por eles.

## A ideia central

Fazer conta é barato. **Mover e esperar dados é caro.** Quase todo problema de desempenho é uma
destas cinco perguntas:

1. **Onde o dado mora** e por quantos lugares ele passa até ser usado?
2. **Em que ordem** ele é lido?
3. **Quem espera quem**, e essa espera era necessária?
4. **Onde se forma fila**, e o que acontece quando ela enche?
5. **Quando o trabalho pode ser considerado feito**, de verdade?

## Como usar

1. Ache o sintoma ou a decisão nas tabelas abaixo.
2. Abra só o capítulo do assunto.
3. Faça a **conta de guardanapo** (seção abaixo) antes de escrever código. Ela elimina a maioria das
   ideias em um minuto.
4. Meça antes, mude uma coisa, meça depois, com o mesmo cenário.
5. Ao responder, separe o que é fato com fonte, o que é conta e o que é hipótese. Sem medida, diga
   "hipótese" e diga qual medida a confirma.

Não aplique otimização daqui num código que não é gargalo. Código simples que cabe no orçamento de
tempo está pronto.

## Capítulos

| Capítulo | Abra quando o assunto for |
|---|---|
| [cpu.md](referencias/cpu.md) | Instruções, pipeline, desvios, SIMD, núcleos P e E, frequência, chamadas ao sistema |
| [memoria.md](referencias/memoria.md) | Cache, RAM, layout de dados, memória virtual, páginas, alocação, vazamento |
| [barramentos.md](referencias/barramentos.md) | PCIe, DMA, interrupção, IOMMU, o caminho de um dado entre as peças |
| [gpu.md](referencias/gpu.md) | Como a GPU executa, filas, cercas, enviar e ler de volta, codificador de vídeo |
| [armazenamento.md](referencias/armazenamento.md) | SSD, cache de páginas, durabilidade, `fsync`, gravar arquivo sem corromper |
| [concorrencia.md](referencias/concorrencia.md) | Threads, travas, atômicos, ordem de memória, filas, relógios e esperas |
| [programacao.md](referencias/programacao.md) | Complexidade, estruturas de dados, números, texto, tempo, invariantes |
| [medicao.md](referencias/medicao.md) | Método, ferramentas no Windows e no Linux, estatística, leis de escala |
| [fontes.md](referencias/fontes.md) | De onde veio cada afirmação, e o que ler para ir fundo |

Se os arquivos não estiverem ao lado deste, leia em
`https://raw.githubusercontent.com/ncfcj/call/main/.claude/skills/fundamentos-de-computacao/` seguido do
caminho, como `referencias/cpu.md` ou `scripts/medir.rs`.

Para os números da máquina de verdade, rode o [medir.rs](scripts/medir.rs), um arquivo Rust sem
dependências que leva uns 15 segundos e usa até 1 GB de RAM: `rustc --edition 2021 -O medir.rs -o medir`, depois
`./medir <pasta do disco a testar>`.

## Escala de tempo

Decore a ordem de grandeza, não o número. A coluna da direita multiplica tudo para que um ciclo
dure um segundo.

| Operação | Tempo típico | Se 1 ciclo fosse 1 s | Origem |
|---|---|---|---|
| Um ciclo a 5 GHz | 0,2 ns | 1 s | [conta] |
| Ler do cache L1 | 1 ns (5 ciclos) | 5 s | [golden-cove] |
| Ler do cache L2 | 3 ns (15 ciclos) | 15 s | [golden-cove] |
| Errar um desvio | 3 a 4 ns (15 a 20 ciclos) | 15 a 20 s | [agner] |
| Ler do cache L3 | 13 ns (67 ciclos) | 1 min | [golden-cove] |
| Ler da RAM, desktop | 70 a 100 ns | 6 a 8 min | [zen5] |
| Trazer uma linha de cache de outro núcleo | uns 20 ns no mesmo bloco; 75 a 200 ns entre blocos ou em servidor | 2 a 17 min | [ccd] [zen5] [medido] |
| Primeiro toque numa página nova de 4 KiB | perto de 1 µs | 1 h ou mais | [medido] |
| Leitura de 64 bytes pelo PCIe, ida e volta | 0,5 a 1,2 µs | 40 min a 1 h 40 | [pcie-bench] |
| Acordar outra thread e ter a resposta | dezenas de µs | dias | [medido] |
| Ler 4 KiB de um SSD NVMe de servidor, com carga | 60 a 130 µs | 3 a 7 dias | [ssd-iq] |
| Quadro a 60 fps | 16,7 ms | 2 anos e meio | [conta] |
| `fsync` num SSD com proteção de energia, dado já enviado | 2 a 140 µs | horas a 8 dias | [fsync-lat] |
| `fsync` num SSD de consumo, dado já enviado | 0,4 a 5 ms, com picos | 3 semanas a 10 meses | [fsync-lat] |

[medido] é o `medir.rs` numa VM de servidor na nuvem (Xeon a 2,1 GHz, 4 CPUs) em 23/12/2026. Num
desktop os tempos de cache e de RAM são menores.

## Vazão: quanto cabe por segundo

| Caminho | Por sentido | Origem |
|---|---|---|
| RAM DDR5-4800 em dois canais | 76,8 GB/s, somando leitura e escrita | [12900k] |
| PCIe 3.0 x4 / x16 | 3,9 / 15,8 GB/s | [conta] sobre [pcie] |
| PCIe 4.0 x4 / x16 | 7,9 / 31,5 GB/s | [conta] sobre [pcie] |
| PCIe 5.0 x4 / x16 | 15,8 / 63,0 GB/s | [conta] sobre [pcie] |
| Memória de uma RTX 4070 SUPER | 504 GB/s | [4070s] |

É o teto teórico. Conte com 75% a 90% no PCIe com blocos grandes, e muito menos com blocos
pequenos. **Muita tabela na internet soma os dois sentidos**: "64 GB/s" num PCIe 4.0 x16 é 32 para
cada lado.

## Conta de guardanapo

Quatro linhas, sempre nesta ordem:

```
volume    = tamanho de um item × itens por segundo
tráfego   = volume × passagens pela RAM (ver abaixo quanto custa uma cópia)
orçamento = 1 s ÷ itens por segundo
atraso    = itens na fila ÷ itens por segundo          (lei de Little)
```

Uma cópia são **2 ou 3 passagens**: lê a origem, escreve o destino e, na escrita comum, antes lê a linha do destino
para o cache. `memcpy` de bloco grande costuma evitar a terceira; laço escrito à mão, não.

**Exemplo, tela 4K a 60 quadros por segundo:**

| | RGBA (4 bytes por pixel) | NV12 (1,5 byte por pixel) |
|---|---|---|
| Um quadro | 33,2 MB | 12,4 MB |
| Por segundo | 1,99 GB/s | 0,75 GB/s |
| Uma cópia na RAM | 4 a 6 GB/s | 1,5 a 2,2 GB/s |
| Subir pelo PCIe 4.0 x16, por quadro | 1,1 ms | 0,4 ms |

Leitura: a banda aguenta. O que pesa é o que vem junto: cada cópia na CPU ocupa um núcleo por
alguns milissegundos de um orçamento de 16,7 ms, expulsa o cache dos outros e pode exigir uma
espera entre CPU e GPU. E cada quadro parado numa fila soma mais 16,7 ms de atraso.

## Sintoma, primeira suspeita e prova

O número ao lado do capítulo é a seção.

| Sintoma | Primeira suspeita | Prova a coletar | Capítulo |
|---|---|---|---|
| Um núcleo em 100%, os outros parados | Trabalho serial numa thread só | CPU por thread, perfil por amostragem | cpu, medicao |
| CPU baixa e mesmo assim lento | Está esperando: disco, trava, GPU, rede | Tempo fora da CPU e quem acordou a thread | concorrencia, medicao |
| CPU alta sem função dominante no perfil | Falta de cache ou excesso de alocação | Contadores de cache, contagem de alocações | memoria 2, 3 e 7 |
| Mais threads e ficou mais lento | Pedaço pequeno demais, trava disputada ou linha de cache dividida | Tempo da conta numa thread só; vazão com 1, 2, 4 e 8 | concorrencia 2 e 3, memoria 4, medicao 6 |
| Memória cresce sem parar | Fila sem limite ou recurso que ninguém solta | Memória privada ao longo do tempo e tamanho das filas | memoria 8, concorrencia 6 |
| Memória alta mas estável | Cache, reserva do alocador ou do driver | Mesmo gráfico por 10 minutos ou mais | memoria 7 e 8 |
| Média boa e travadas de vez em quando | Fila, coleta do SSD, falta de página, agendador | p99 e pior caso, com hora de cada um | medicao |
| Atraso que cresce com o tempo | Produtor mais rápido que consumidor | Tamanho da fila por segundo | concorrencia 6 |
| Atraso fixo e grande, tudo ocioso | Quadros ou blocos parados em filas de propósito | Tabela de atraso por etapa, com as filas em linhas próprias | medicao 8, concorrencia 6, gpu 6 |
| GPU com uso baixo e quadros lentos | CPU esperando a GPU, ou o contrário | Linha do tempo das duas juntas | gpu |
| CPU alta ao mexer com vídeo ou imagem | Imagem indo e voltando entre GPU e RAM | Contar cópias e conversões por quadro | barramentos, gpu |
| Gravação lenta com pouco volume | Um `fsync` por operação pequena, ou trava no banco | Quantidade e tempo de cada `fsync`; em que cada conexão espera | armazenamento 4 e 7 |
| Dado sumiu depois de queda de energia | Gravou mas não confirmou no disco | Procurar o `fsync` do arquivo e da pasta | armazenamento |
| Só falha em ARM ou só em release | Corrida ou ordem de memória errada | Verificador de corridas, revisão dos atômicos | concorrencia |
| Espera de 1 ms vira 15 ms no Windows | Resolução do relógio do sistema | Distribuição do tempo real da espera que o programa usa | concorrencia 7 |

## Decisões comuns

| Decisão | Resposta padrão | Mude quando |
|---|---|---|
| Vetor contíguo ou lista, árvore, mapa | Vetor. Percorrer em ordem é o que a CPU faz melhor | A busca por chave domina e a quantidade é grande, com medida |
| Uma thread ou várias | Uma, até a medida mostrar que falta CPU | O trabalho divide em pedaços independentes e grandes |
| CPU ou GPU | CPU | São dados em massa, com o mesmo cálculo para todos, ou o dado já está na GPU |
| Trazer o dado da GPU para a CPU | Não trazer | O destino é a CPU, como no codificador em software. Reduza e converta na GPU antes (gpu 5) |
| Tamanho da fila | Limitada e pequena, com regra do que fazer cheia | Vazão importa mais que atraso, como em gravação de arquivo |
| Fila cheia em tempo real | Jogar fora o mais velho | O item depende do anterior, como vídeo **já comprimido**: descarte antes de codificar (concorrencia 6). Se cada item é essencial, segure quem produz |
| Guardar resultado em cache | Não guardar | A conta é cara, repete muito e existe regra clara para invalidar e limitar |
| Trava ou estrutura sem trava | Trava, com trecho curto | A medida mostra disputa e não dá para dividir o dado por thread |
| `fsync` a cada gravação | Agrupar várias gravações num `fsync` | Cada operação precisa sobreviver à queda antes de responder |
| Biblioteca pronta ou própria | Pronta, medida no nosso caso | Ela impede algo que o produto precisa, com prova |

## Revisão rápida de um projeto ou PR

- [ ] A conta de guardanapo foi feita com o pior caso real, não com o médio?
- [ ] Toda fila, cache e lista que cresce tem limite, e está escrito o que acontece quando enche?
- [ ] Quantas vezes o dado é copiado, convertido ou alocado por item? Dá para tirar uma?
- [ ] O caminho por quadro ou por pacote aloca memória, grava em disco, escreve log ou pega trava?
- [ ] Alguma thread com prazo (áudio, desenho, rede) pode esperar por outra sem prazo?
- [ ] Todo recurso (memória, textura, arquivo, thread) tem um dono e um momento certo de ser solto?
- [ ] O que acontece com o dobro de usuários, e com o dobro do tamanho? Cresce em linha reta?
- [ ] O dado que não pode sumir é confirmado no disco antes de a resposta sair?
- [ ] A medida foi feita em versão otimizada, repetida, com p99 além da média, e no hardware do usuário?

## Enganos frequentes

- **"Está usando 100% da CPU, então é eficiente."** Pode estar girando à toa ou parado esperando a
  RAM: o sistema conta espera por memória como CPU ocupada. [cpu-engana]
- **"O(1) é mais rápido que O(n)."** Só a partir de um tamanho. Para poucos itens, percorrer um
  vetor costuma ganhar de uma tabela de espalhamento.
- **"Buffer maior resolve o engasgo."** Ele troca engasgo por atraso. Se quem consome é mais lento,
  só demora mais para estourar.
- **"SSD é rápido, `fsync` não importa."** A mesma gravação durável leva dezenas de µs num modelo
  e alguns ms em outro.
- **"A GPU é mais rápida que a CPU."** Ela tem mais vazão. Cada operação isolada demora mais, e ainda
  há a viagem de ida e volta.
- **"Funcionou no x86, o atômico está certo."** O x86 esconde erros de ordem que o ARM mostra.
- **"Memória alta é vazamento."** Vazamento é crescer sem parar com carga constante.
- **"Medi uma vez e ficou 5% melhor."** Só trocar a ordem de ligação dos arquivos já move o
  resultado em até 8% [wrong-data].

## Etiquetas de origem

- `[nome]`: fonte listada em [fontes.md](referencias/fontes.md).
- `[conta]`: calculado aqui.
- `[medido]`: saiu do `medir.rs` na máquina descrita acima.
- `[livro]`: conhecimento consolidado, com o capítulo certo indicado em fontes.md.
- `[caso]`: aconteceu no Call, com o PR indicado.
