# Medição: achar o gargalo e provar a melhora

Sumário: 1. O método · 2. Recurso por recurso (USE) · 3. Dentro e fora da CPU · 4. Ferramentas · 5. Estatística ·
6. Leis que limitam o ganho · 7. Armadilhas de microteste · 8. Orçamento de atraso · 9. Modelo de relatório

## 1. O método

1. **Defina "bom" com número.** "Quadro em até 16 ms em 99% dos casos no PC do usuário", não "mais rápido".
2. **Reproduza** com um cenário que se repete.
3. **Meça o todo** antes das partes. Onde o tempo passa?
4. **Faça a conta** do esperado. Se a medida discorda por 10 vezes, um dos dois está errado, e descobrir qual é a
   pista.
5. **Uma hipótese, uma mudança.**
6. **Meça de novo**, no mesmo cenário, alternando antes e depois.
7. **Ficou igual? Desfaça.** Complicação sem ganho é prejuízo.
8. Deixe o medidor no projeto e o número na documentação.

Ordem em que os ganhos costumam aparecer: não fazer o trabalho; fazer uma vez só; fazer menos; mover menos dados;
esperar menos; dividir entre núcleos; e só no fim, fazer cada conta mais rápido.

## 2. Recurso por recurso: método USE [use]

Para **cada** recurso, três perguntas: **uso** (quanto do tempo ocupado), **saturação** (quanto trabalho na fila) e
**erros**. Comece pelos erros, que são rápidos de ver.

| Recurso | Uso | Saturação | Linux [use-linux] | Windows |
|---|---|---|---|---|
| CPU | % por núcleo | Threads prontas esperando | `mpstat -P ALL 1`, `vmstat 1` coluna `r` | Monitor de Recursos; tempo Ready no WPA |
| RAM | Em uso, disponível | Troca com o disco, OOM | `free -m`, `vmstat 1` `si`/`so`, `dmesg` | Confirmada, páginas por segundo |
| Disco | % ocupado | Fila, tempo de resposta | `iostat -xz 1` | Fila e tempo no Monitor de Recursos |
| Rede | Taxa contra o limite | Descartes, reenvios | `ip -s link`, `nstat` | Adaptador, estatísticas do UDP |
| GPU | Por motor | Quadros em fila | `nvidia-smi dmon` | Gerenciador, GPUView |
| Do programa | Conjunto de threads, conexões | Tamanho e idade das filas | métricas próprias | métricas próprias |

- **Média esconde rajada.** 80% em 5 minutos pode ser 100% por segundos inteiros, e é nesses que o usuário sente. [use]
- Olhe **por núcleo**. 6% num PC de 16 threads é um núcleo cheio.
- No Linux, `/proc/pressure/{cpu,memory,io}` diz direto quanto tempo se perdeu esperando: `some` é alguém parado, `full` é
  todo mundo. Existe por contêiner também. [psi] É o melhor primeiro comando num servidor.
- Dentro de contêiner, confira o limite dele: a CPU pode estar sendo cortada com a máquina folgada (`cpu.stat`,
  `nr_throttled`).

Para serviço, some as três da requisição: **taxa, erros, duração**.

## 3. Dentro e fora da CPU

O tempo de uma operação é **executando + pronta sem vez + esperando**. Perfil comum só vê o primeiro.

- **Perfil por amostragem** (na CPU): onde gasta. Leia o gráfico de chamas pela **largura**, não pela altura.
- **Fora da CPU:** quem parou e **quem acordou**. Siga de trás para frente até achar quem estava trabalhando. No WPA,
  é o *CPU Usage (Precise)*, com as colunas Ready e Readying Thread. [wpa]
- **Linha do tempo** (Tracy, Perfetto, spans próprios): a melhor para quadros e atraso, porque mostra a ordem.
- **Contadores do processador:** falta de cache, desvio errado, instruções por ciclo. Abaixo de 1 sugere espera por
  memória; o próprio autor avisa que o limite é uma regra de bolso dele. [cpu-engana]

Percentual de CPU engana: tempo parado esperando a RAM conta como ocupado. [cpu-engana]

## 4. Ferramentas

| Pergunta | Windows | Linux |
|---|---|---|
| Qual função gasta CPU? | WPR e WPA, Visual Studio, `samply` | `perf record -g`, `samply` |
| Por que ficou parado? | WPA (Precise) | `perf sched`, `offcputime` (bcc) |
| Quem aloca? | WPA (Heap), Visual Studio, `dhat` | `heaptrack`, `dhat` |
| Cache e desvios? | VTune, AMD uProf | `perf stat -d`, `perf c2c` (linha dividida) |
| CPU e GPU na mesma linha? | GPUView, PIX, WPA | Perfetto, `nvidia-smi` |
| Quadros entregues e atraso? | PresentMon | MangoHud |
| Disco de verdade? | DiskSpd | `fio`, `pg_test_fsync` |
| O que ele pede ao sistema? | Process Monitor | `strace -c`, `bpftrace` |
| Os limites desta máquina? | `medir.rs`, Intel MLC | `medir.rs`, Intel MLC |

O Visual Studio serve para um programa só; o WPA vê o PC inteiro, com drivers, disco e vários processos. [ms-tools]
Tempo de GPU só com marcador dentro dela.

Observar custa. Amostragem a 1.000 vezes por segundo quase não aparece; `strace` deixa o programa muitas vezes mais
lento. Compare com e sem a ferramenta.

## 5. Estatística

- **Percentis, não média.** p50 é o comum, p99 é o que irrita, o máximo mostra a trava. A 60 quadros por segundo, p99 ruim
  é **uma falha a cada 1,7 segundo**. [conta]
- **Não tire média de percentis.** Guarde histogramas e some.
- **A cauda se multiplica:** se um pedido depende de 100 servidores e cada um é lento em 1% das vezes, 63% dos pedidos são
  lentos. [cauda]
- **Omissão coordenada:** se o testador espera a resposta para mandar o próximo, uma parada de 1 s vira **uma** amostra ruim
  em vez de centenas. Mande em ritmo fixo e conte a partir do instante em que **deveria** ter mandado.
- Repita e mostre a variação. Diferença menor que a variação não é diferença. Alterne A, B, A, B, porque a máquina esquenta.
- Para tempo de uma função pura, o **mínimo** é bom resumo: ruído só soma. Para o que o usuário sente, percentis.

O resultado pode vir do acaso da montagem: só trocar a ordem de ligação fez `-O3` parecer 8% melhor ou 7% pior que `-O2`.
[wrong-data] Desconfie de ganho abaixo de 10% sem repetição em condições variadas.

## 6. Leis que limitam o ganho

**Amdahl:** acelerar uma parte só rende conforme o tamanho dela. `ganho = 1 ÷ ((1 − p) + p ÷ s)`.

| Parte acelerada | Com 8 vezes | Com infinito |
|---|---|---|
| 10% | 1,10 | 1,11 |
| 50% | 1,78 | 2 |
| 90% | 4,7 | 10 |
| 95% | 5,9 | 20 |

Antes de otimizar, veja quanto sobraria se aquilo custasse zero. Se não basta, procure outra coisa.

**Gustafson:** com mais máquina costuma-se fazer **mais** trabalho, não o mesmo mais rápido. A parte serial pesa menos.

**Lei universal de escala** [usl]: com `p` processadores, `C(p) = p ÷ (1 + σ(p − 1) + κp(p − 1))`. σ é a disputa (fila numa
trava), κ é o custo de combinar uns com os outros. Com κ acima de zero há um **pico em √((1 − σ) ÷ κ)**, e depois dele
adicionar threads piora. Exemplo: σ = 5% e κ = 0,1% dão o pico perto de 31. [conta] Meça com 1, 2, 4 e 8 e ajuste a curva
antes de comprar máquina.

**Little:** `itens dentro = taxa × tempo`. Serve de conferência: se a fila, a taxa e o tempo medidos não fecham, uma
das medidas está errada.

## 7. Armadilhas de microteste

- O compilador apagou a conta: use `black_box` na entrada e na saída.
- Dados pequenos demais cabem no L1; o caso real, não.
- Dados sempre iguais treinam o previsor de desvio.
- Primeira volta fria: páginas, cache, frequência. Aqueça e descarte, ou meça o frio de propósito.
- Versão de depuração, notebook na bateria, plano de energia, antivírus, outro programa aberto.
- Ler o relógio custa de dezenas a centenas de ciclos [qpc]: para operação de poucos ns, meça muitas de uma vez.
- Máquina virtual na nuvem tem vizinhos. Serve para comparar, não para prometer número.
- **Ganhou no microteste e nada no programa?** Então não era o gargalo.

## 8. Orçamento de atraso

Para qualquer coisa interativa, escreva a tabela **antes** e preencha a coluna da direita com medida:

| Etapa | Orçamento | Medido p50 | Medido p99 |
|---|---|---|---|
| Capturar | | | |
| Preparar | | | |
| Fila | | | |
| Rede | | | |
| Fila | | | |
| Apresentar | | | |
| **Total** | | | |

Cada item leva a hora de entrada e de saída de cada etapa. As **filas têm linha própria**: é onde o atraso se esconde. Some
os p50 para conferir com o total medido; os p99 não se somam.

Referências de percepção [livro]: até 100 ms parece imediato; em 1 s a pessoa perde o fio; conversa de voz se degrada quando
o atraso de ida passa de uns 150 ms; controlar algo na tela pede bem menos que 100.

## 9. Modelo de relatório

```
Cenário:   o que foi feito, por quanto tempo, com quais dados
Máquina:   CPU, RAM, GPU, sistema, versão do programa e modo de compilação
Antes:     p50, p99, máximo, CPU, memória, quantas repetições
Depois:    os mesmos
Conta:     o ganho esperado e por quê
Conclusão: vale ou não, e o que não foi medido
```
