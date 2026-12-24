# Memória: cache, RAM e memória virtual

Sumário: 1. Hierarquia · 2. Linha de cache e localidade · 3. Layout de dados · 4. Coerência entre
núcleos · 5. Como a RAM funciona · 6. Memória virtual · 7. Alocação · 8. Vazamento ou crescimento ·
9. NUMA · 10. Regras práticas

## 1. Hierarquia

SRAM é rápida e grande no silício: seis transistores por bit. DRAM é densa e lenta: um transistor e
um capacitor [drepper]. Daí vem a escada: pouca memória rápida perto, muita memória lenta longe.

| Nível | Exemplo: núcleo P do i9-12900K | Exemplo medido em VM de servidor |
|---|---|---|
| L1 de dados | 48 KB, 5 ciclos [golden-cove] | 2 ns |
| L2 | 1,25 MB, 15 ciclos, 2,9 ns [golden-cove] | 6 a 9 ns |
| L3 | 30 MB, divididos entre núcleos, 67 ciclos [golden-cove] | 55 a 270 ns, até 256 MiB |
| RAM | Dezenas de GB | 260 a 280 ns, em 1 GiB |

A VM tem L3 de 260 MiB dividido com outros clientes, e o número dela inclui o erro de TLB de páginas de 4 KiB. Com páginas
de 2 MiB, uma cópia modificada do teste de 1 GiB caiu de 268 para 177 ns: um terço da "latência da RAM" era tradução de endereço.

Num Ryzen 9950X com DDR5-6000, a RAM leva pouco mais de 70 ns. [zen5]

Pense em **conjunto de trabalho**: quantos bytes o trecho quente toca por volta. Se cabe no L2, está
bom. Se passa do L3, o desempenho é o da RAM. Existem **degraus**, não uma rampa: dobrar os dados
pode não mudar nada ou multiplicar o tempo por cinco.

## 2. Linha de cache e localidade

A unidade de transferência é a **linha de 64 bytes** em x86 e na maioria dos ARM; nos chips da Apple,
128. Ler 1 byte traz a linha inteira.

- **Localidade espacial:** use os vizinhos do que já veio.
- **Localidade temporal:** use de novo antes que saia.
- **Prefetch:** a CPU percebe acesso em sequência e busca antes. Foi assim que o acesso sequencial caiu
  de mais de 200 para perto de 9 ciclos nos testes do Drepper [drepper-cache].

A mesma matriz de 256 MiB somada na ordem da memória levou 54 a 102 ms; coluna por coluna, 458 a 519 ms. De **4 a 10 vezes** mais
lento com a mesma conta. A diferença soma localidade, erro de TLB e o SIMD, que só o laço em ordem aproveita. [medido]

**Associatividade:** cada endereço só pode ficar em algumas posições do cache. Pular em potências de
2 exatas (4096 bytes, imagem com largura de 4096) faz tudo cair nas mesmas posições e uma expulsa a
outra, mesmo com cache sobrando. Sintoma: um tamanho específico é bem mais lento que os vizinhos.

## 3. Layout de dados

**Struct de vetores contra vetor de structs.** Se o laço usa um campo de muitos objetos, guarde o
campo junto:

```
vetor de structs:   [x y z cor nome][x y z cor nome]...   traz nome para somar x
struct de vetores:  [x x x x ...][y y y y ...]            só o que o laço usa, e vetoriza
```

Se cada volta usa o objeto inteiro, o vetor de structs está certo. Dá para ficar no meio: separar
**campos quentes** dos **frios**, com os frios atrás de um índice.

Outras alavancas:

- **Índice no lugar de ponteiro:** 4 bytes em vez de 8, dados contíguos e fácil de gravar.
- **Ordem dos campos:** o alinhamento cria buracos. Em C, do maior para o menor. O Rust reordena
  sozinho, a não ser com `repr(C)`.
- **Tipo do tamanho certo:** `u8` ou `u16` numa lista grande cabe 4 vezes mais por linha.
- **Processar em blocos:** faça as várias etapas num pedaço que cabe no L2 e passe ao próximo, em vez
  de passar a lista inteira em cada etapa.
- **Uma passada só:** duas funções que percorrem a mesma lista enorme leem a RAM duas vezes.

## 4. Coerência entre núcleos

Cada núcleo tem seu L1 e L2, e o hardware mantém todos de acordo. A regra (família MESI): **muitos
leitores ou um escritor por linha**. Para escrever, o núcleo pede posse e invalida as cópias dos
outros [drepper-cache].

- **Leitura compartilhada é de graça.** Dado que não muda pode ser lido por todos.
- **Escrita compartilhada é cara**, com ou sem trava. A linha viaja entre núcleos. Num 9950X são uns 20 ns dentro do mesmo
  bloco e perto de 200 entre os dois blocos no lançamento [zen5]; um firmware baixou a segunda para uns 75. [ccd]
- **Compartilhamento falso:** duas variáveis independentes na mesma linha, cada uma escrita por uma
  thread. Quatro threads somando em contadores próprios: 7 a 12 ns por soma com contadores afastados, **115 a 145
  ns** com eles lado a lado, o mesmo preço de todas usarem o mesmo contador. [medido]

Solução: cada thread acumula numa variável local e publica no fim. Se precisa ficar em memória
dividida, alinhe a 64 bytes, ou a 128, porque os Intel buscam linhas em par [padding].

## 5. Como a RAM funciona

- A memória é uma grade. Abrir uma **linha da grade** custa; ler vizinhos na linha aberta é barato.
  Mais um motivo para acesso em sequência.
- Os capacitores vazam e precisam de **renovação** constante: a cada 64 ms até o DDR4 [drepper], a cada 32 ms ou menos no
  DDR5 [ddr5]. Durante ela, aquele
  banco não atende. É uma das causas de a latência variar.
- **Canais** somam vazão, não reduzem latência. Um pente só num PC de dois canais corta a banda pela
  metade: primeira coisa a conferir num PC lento.
- **DDR5:** cada pente tem dois subcanais de 32 bits, com rajada de 16, que entrega os mesmos 64
  bytes de uma linha de cache [ddr5].
- **ECC:** o que todo DDR5 tem dentro do chip corrige sozinho e não avisa. O ECC de servidor cobre o
  caminho até a CPU e registra o erro [ddr5]. Dado importante merece soma de verificação no software.
- **Latência quase não melhorou em vinte anos; a vazão, muito.** Por isso, projete para sequência.
- A RAM é de todos: um processo que copia 20 GB/s deixa os outros mais lentos sem usar a CPU deles. A
  placa de vídeo integrada também come dessa banda.

## 6. Memória virtual

Cada processo vê endereços próprios. O sistema os traduz para a RAM em **páginas**, de 4 KiB em geral.

- **TLB** é o cache das traduções. Com 2.048 entradas de 4 KiB, cobre 8 MiB [conta]. Pular por
  centenas de MB erra o TLB além do cache. Páginas de 2 MiB cobrem 512 vezes mais, à custa de memória
  desperdiçada e pausas para juntar espaço [thp].
- **Falta de página leve:** pedir memória só reserva endereço. A RAM entra no **primeiro toque**, com o
  sistema zerando a página. Medido: 940 a 1.030 ns por página nova, contra 30 ns numa já usada. Um
  quadro 4K RGBA são 8.100 páginas: **perto de 8 ms** se vier de memória nova. [medido] [conta]
- **Falta de página pesada:** a página está no disco. Num NVMe, umas 100 vezes pior que a leve; num disco rígido, umas
  10 mil. [conta] Se aparece durante o uso,
  falta RAM.
- **Mapear arquivo** (`mmap`) evita uma cópia, mas cada leitura pode virar espera de disco escondida e
  um erro de disco vira queda do processo.
- **Reservar não é ter:** no Linux, por padrão, o pedido grande "dá certo" e o processo pode ser morto
  depois (OOM killer). No Windows, reservar endereço (`MEM_RESERVE`) não custa; **confirmar**
  (`MEM_COMMIT`, o que o heap faz) conta no limite de *commit* e falha na hora se ele acabar.

O que cada número mede:

| Número | Windows | Linux | Serve para |
|---|---|---|---|
| Presente na RAM | Conjunto de trabalho | RSS | Pressão na máquina agora. Inclui páginas divididas |
| Só deste processo | Bytes privados, "Tamanho da confirmação" [win-mem] | USS: `Private_Clean` + `Private_Dirty` em `smaps_rollup` | **Achar vazamento** |
| Endereço reservado | Bytes virtuais | VSZ | Quase nada em 64 bits |

A coluna padrão do Gerenciador de Tarefas pode cair ao minimizar sem o programa ter soltado nada:
compare bytes privados. Eles contam o confirmado, mesmo fora da RAM, e o USS só o que está na RAM: não
compare um com o outro. A memória da placa de vídeo tem contador próprio: no Windows, as colunas "Memória de GPU dedicada" e
"compartilhada" na aba Detalhes, ou o contador de desempenho `GPU Process Memory`.

## 7. Alocação

- **Pilha:** mover um ponteiro. Já está no cache. Limitada: 1 MB na thread principal do Windows, 8 MB
  no Linux, por padrão. Vetor grande vai para o heap.
- **Heap:** o alocador procura espaço, às vezes com trava, às vezes chamando o sistema. Pequena e
  reaproveitada, dezenas de nanossegundos. Grande, costuma ir direto ao sistema e paga o primeiro
  toque de cada página toda vez.
- **Soltar não devolve na hora.** O alocador guarda para reusar. Por isso a memória não cai logo.
- **Fragmentação:** muitos blocos de tamanhos variados e vidas misturadas deixam buracos inúteis.

Num caminho que repete 60 ou mais vezes por segundo:

1. **Aloque uma vez e reaproveite.** Um conjunto fixo de 2 a 4 buffers.
2. **Reserve a capacidade certa** antes de encher uma lista.
3. **Junte por vida:** o que nasce e morre junto vai na mesma arena.
4. **Não reaproveite buffer que outro ainda lê.** GPU, codificador e DMA leem depois que a chamada volta.
   Espere o aviso de que terminaram.

## 8. Vazamento ou crescimento

| Curva dos bytes privados com carga constante | Diagnóstico |
|---|---|
| Sobe em linha reta | Vazamento ou fila sem limite |
| Sobe e estabiliza | Cache enchendo, reserva do alocador. Decida se o teto é aceitável |
| Sobe em degraus ligados a uma ação | Algo por abertura de tela, por conexão ou por pessoa não é solto |
| Serrote | Normal em linguagem com coletor de lixo; ruim se cresce o ponto mais baixo |

**Leia a inclinação**, antes de qualquer ferramenta, das duas formas:

```
tamanho do que escapa   = MB por segundo ÷ eventos por segundo
itens que escapam por s = MB por segundo ÷ tamanho de um item
```

Exemplo: 130 MB/s a 60 quadros por segundo são 2,2 MB por quadro, que não parece nada conhecido. Pela segunda conta, são 10 quadros
4K em NV12 por segundo: sinal de fila em que o consumidor é um pouco mais lento que o produtor, ou de só parte dos quadros ser solta.

**[caso] Tela compartilhada no Call:** cada quadro virava uma textura nova na placa em vez de atualizar a
mesma, a causa provável do consumo alto. A correção foi criar as texturas uma vez, escrever por cima e guardar só o quadro mais novo numa
vaga única. Na medição em nuvem, 4K60 foi de 964 para 809 MB e de 19 para 44 quadros por segundo.
(Call PR 118)

Linguagem com posse, como Rust, impede uso depois de solto, mas não impede vazamento: ciclo de contagem
de referência, mapa que só recebe, tarefa que nunca termina, fila sem limite e handle do sistema
continuam possíveis.

## 9. NUMA

Servidor com dois processadores tem RAM perto de cada um; a do outro é mais lenta. O sistema coloca a
página perto de quem **tocou primeiro**: inicialize na thread que vai usar. Desktop comum tem um nó só, mas
Ryzen com dois blocos tem dois L3 e efeito parecido entre núcleos.

## 10. Regras práticas

- Desenhe os dados antes do código: quantos, de que tamanho, quem lê, quem escreve, em que ordem.
- Contíguo, pequeno e em sequência ganha de esperto e espalhado.
- Menos memória é mais velocidade: cabe mais no cache.
- Um dono por dado que muda; livre para ler o que não muda.
- Medir memória é medir a curva por 10 minutos ou mais, nunca um instante.
