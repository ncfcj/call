# Fontes

"Abertas" foram lidas, no todo ou em parte, em 23/12/2026 para esta skill. "Para ir fundo" são obras de referência: delas vêm os
conceitos marcados com `[livro]`, consolidados na área, mas os trechos não foram conferidos um a um.

## Abertas

| Etiqueta | Fonte | O que sustenta | Cuidado |
|---|---|---|---|
| [agner] | [Agner Fog, The microarchitecture of Intel, AMD and VIA CPUs](https://mail.agner.org/optimize/microarchitecture.pdf), edição de 23/05/2026 | Penalidade de desvio errado | A parte dos chips mais novos não foi lida |
| [golden-cove] | Chips and Cheese, [Popping the Hood on Golden Cove](https://chipsandcheese.com/p/popping-the-hood-on-golden-cove) e [Golden Cove's Caches](https://old.chipsandcheese.com/2022/02/11/going-armchair-quarterback-on-golden-coves-caches/) | Janela, larguras e ciclos de L1, L2 e L3 | Os 5, 15 e 67 ciclos são os parâmetros da simulação do segundo artigo; só o L2 aparece também em ns |
| [zen5] | Chips and Cheese, [Ryzen 9950X](https://chipsandcheese.com/p/amds-ryzen-9950x-zen-5-on-desktop) | RAM e troca entre núcleos | Um modelo, uma memória |
| [ccd] | [AnandTech, 9950X](https://at-web1.www.anandtech.com/show/21524/the-amd-ryzen-9-9950x-and-ryzen-9-9900x-review/3) e [Tom's Hardware, firmware](https://www.tomshardware.com/pc-components/cpus/amd-microcode-improves-cross-ccd-latency-on-ryzen-9000-cpus-ryzen-9-9900x-and-ryzen-9-9950x-cross-ccd-latency-cut-in-half-to-match-previous-gen-models) | Troca entre núcleos, no bloco e entre blocos | A queda para 75 ns vem do teste de um usuário |
| [12900k] | Intel, [ficha do i9-12900K](https://www.intel.com/content/www/us/en/products/sku/134599/specifications.html) | Núcleos, vias, banda, energia | Exemplo de desktop, não padrão |
| [topdown] | Intel VTune, [Top-Down Microarchitecture Analysis](https://www.intel.com/content/www/us/en/docs/vtune-profiler/cookbook/current/top-down-microarchitecture-analysis-method.html) | As quatro caixas e as faixas | Faixas de cargas da própria Intel |
| [qos] | Microsoft, [Quality of Service](https://github.com/MicrosoftDocs/win32/blob/docs/desktop-src/ProcThread/quality-of-service.md) | Níveis de thread e núcleos P e E | |
| [drepper] | Ulrich Drepper, [What every programmer should know about memory, parte 1](https://lwn.net/Articles/250967/) | SRAM, DRAM, renovação | 2007: valem os princípios |
| [drepper-cache] | Drepper, [parte 2, caches](http://lwn.net/Articles/252125/) | Prefetch, MESI, associatividade | 2007 |
| [padding] | [Should the cache padding size of x86-64 be 128 bytes?](https://stackoverflow.com/questions/72126606/should-the-cache-padding-size-of-x86-64-be-128-bytes) | 64 ou 128 bytes de afastamento | Fórum com medição; efeito em Intel, não em AMD |
| [ddr5] | Wikipedia, [DDR5 SDRAM](https://en.wikipedia.org/wiki/DDR5_SDRAM) | Subcanais, rajada, ECC interno | Fonte secundária: a norma da JEDEC é paga |
| [thp] | Kernel Linux, [Transparent Hugepage Support](https://docs.kernel.org/6.16/admin-guide/mm/transhuge.html) | Páginas grandes, ganho e custo | |
| [win-mem] | Microsoft, [Memory Performance Information](https://learn.microsoft.com/en-us/windows/win32/memory/memory-performance-information) | Nome de cada contador | |
| [pcie] | Tom's Hardware, [PCI Express roadmap](https://www.tomshardware.com/pc-components/motherboards/pci-express-roadmap-the-path-to-1tb-s-with-pci-8-0-the-challenges-of-integration-and-beyond) | Taxa e codificação por geração | As vazões dela somam os dois sentidos |
| [pcie6] | Glenn Lockwood, [PCIe Gen6](https://glennklockwood.com/garden/PCIe-Gen6) | Eficiência de 92,2% | |
| [pcie7] | PCI-SIG na SNIA, [PCIe 7.0](https://www.snia.org/sites/default/files/2025-05/SNIA-SDC23-DasSharma-PCIe-7.0-Specification-Bandwidth.pdf) | PAM4 e taxa | Apresentação anterior à versão final |
| [pcie-bench] | Neugebauer e outros, [Understanding PCIe performance for end host networking](https://www.cl.cam.ac.uk/teaching/1011/R02/papers/p327-neugebauer.pdf), SIGCOMM 2018 | Latência, cabeçalho, IOMMU | PCIe 3.0 x8, Xeons de 2018 |
| [dma] | Kernel Linux, [Dynamic DMA mapping Guide](https://docs.kernel.org/7.3/core-api/dma-api-howto.html) | Endereços, coerência, posse do buffer | |
| [msi] | Kernel Linux, [MSI Driver Guide](https://docs.kernel.org/5.19/PCI/msi-howto.html) | Interrupção por mensagem e ordem | |
| [4070s] | TechPowerUp, [RTX 4070 SUPER](https://techpowerup.com/review/nvidia-geforce-rtx-4070-super-founders-edition/single-page.html) | Banda e ligação | Exemplo |
| [gpu-lat] | Chips and Cheese, [Measuring GPU Memory Latency](https://old.chipsandcheese.com/2021/04/16/measuring-gpu-memory-latency/) | Latência em GPU e CPU | Gerações de 2013 e 2020; os testes não são idênticos |
| [cuda] | NVIDIA, [CUDA Programming Guide](https://docs.nvidia.com/cuda/cuda-programming-guide/01-introduction/programming-model.html) | Warps e divergência | |
| [occupancy] | AMD GPUOpen, [Occupancy explained](https://gpuopen.com/learn/occupancy-explained/) | Ondas e registradores | RDNA 2 e 3 |
| [d3d12-heap] | Microsoft, [D3D12_HEAP_TYPE](https://learn.microsoft.com/windows/win32/api/d3d12/ne-d3d12-d3d12_heap_type) | Tipos de memória | |
| [mem-pools] | Matt Pettineo, [GPU Memory Pools in D3D12](https://therealmjp.github.io/posts/gpu-memory-pool) | Onde cada tipo mora, e medições | Blog com código e números |
| [gpu-upload] | Microsoft, [GPU Upload Heaps](https://microsoft.github.io/DirectX-Specs/d3d/D3D12GPUUploadHeaps.html) | Resizable BAR e orçamento | |
| [wc] | Fabian Giesen, [Write combining is not your friend](https://fgiesen.wordpress.com/2013/01/29/write-combining-is-not-your-friend) | Regras de escrita | Lido por uma cópia |
| [d3d12-tex] | Microsoft, [Upload and readback of texture data](https://learn.microsoft.com/en-us/windows/win32/direct3d12/upload-and-readback-of-texture-data) | 256 e 512 bytes | |
| [d3d12-filas] | Microsoft, [Multi-engine synchronization](https://learn.microsoft.com/en-ie/windows/win32/direct3d12/user-mode-heap-synchronization) | Filas e cercas | |
| [d3d-map] | Microsoft, [Copying and accessing resource data](https://learn.microsoft.com/en-ie/windows/win32/direct3d10/d3d10-graphics-programming-guide-resources-mapping) | Espera de dois quadros | Escrito para o Direct3D 10; o princípio vale |
| [nvenc] | NVIDIA, [NVENC Application Note 13.1](https://docs.nvidia.com/video-technologies/video-codec-sdk/13.1/nvenc-application-note/index.html) | Quadros por segundo e sessões | RTX 4090 na frequência máxima; o limite de sessões muda por versão |
| [spdk] | SPDK, [SSD internals](https://src.rcs.uwaterloo.ca/xref/spdk/doc/ssd_internals.md) | Blocos, mapa, coleta | |
| [flash-survey] | [Device-Level Optimization Techniques for SSDs: A Survey](https://arxiv.org/html/2507.10573v2), 2025 | Tempos por célula | Varia por fabricante |
| [ssd-iq] | Haas e outros, [SSD-iq](https://www.vldb.org/pvldb/vol18/p4295-haas.pdf), PVLDB 2025 | Latência, cauda e amplificação | Nove SSDs de servidor, com 25% da carga de escrita anunciada |
| [fsync-lat] | Mark Callaghan, [SSDs, power loss protection and fsync latency](https://smalldatum.blogspot.com/2026/01/ssds-power-loss-protection-and-fsync.html), 2026 | Tempo de `fsync` | Poucas unidades de cada. O_DIRECT, tempo só da confirmação |
| [qlc] | Tom's Hardware, [Samsung 870 QVO](https://www.tomshardware.com/reviews/samsung-870-qvo-sata-ssd/3) | Queda depois da parte rápida | Modelo de 1 TB |
| [fsync-falha] | Rebello e outros, [Can Applications Recover from fsync Failures?](https://www.usenix.org/conference/atc20/presentation/rebello), USENIX ATC 2020 | Falha de `fsync` | |
| [sqlite] | SQLite, [Atomic Commit](https://www.sqlite.org/atomiccommit.html) | O que supor do disco | |
| [pg-async] | PostgreSQL, [Asynchronous Commit](https://www.postgresql.org/docs/current/wal-async-commit.html) | Perder contra corromper | |
| [pg-stats] | PostgreSQL, [Monitoring statistics](https://www.postgresql.org/docs/current/monitoring-stats.html) | Nomes das esperas | Os nomes mudam entre versões |
| [win-cache] | Microsoft, [File Caching](https://learn.microsoft.com/en-us/windows/win32/fileio/file-caching) | Gravação adiada | |
| [win-flush] | Microsoft, [Flushing System-Buffered I/O](https://learn.microsoft.com/en-us/windows/win32/fileio/flushing-system-buffered-i-o-data-to-disk) | Fechar não grava | |
| [nobuf] | Raymond Chen, [NO_BUFFERING e WRITE_THROUGH](https://devblogs.microsoft.com/oldnewthing/20210729-00/?p=105494) | As quatro combinações | |
| [wsl-fs] | Microsoft, [Working across file systems](https://learn.microsoft.com/en-us/windows/wsl/filesystems) | Onde guardar arquivos no WSL | |
| [io_uring] | [io_uring(7)](https://man7.org/linux/man-pages/man7/io_uring.7.html) | Anéis, lote e ordem | |
| [x86-tso] | Sewell e outros, [x86-TSO](https://www.cl.cam.ac.uk/~mom22/cacm10.pdf), CACM 2010 | Ordem de memória no x86 | |
| [timer-res] | Microsoft, [timeBeginPeriod](https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod) | Mudanças por versão do Windows | |
| [set-proc] | Microsoft, [SetProcessInformation](https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-setprocessinformation) | Manter a resolução com a janela escondida | |
| [timer-hr] | Microsoft, [CreateWaitableTimerExW](https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-createwaitabletimerexw) | Temporizador de alta resolução | |
| [go-timer] | Microsoft DevBlogs, [High-resolution timers on Windows](https://devblogs.microsoft.com/go/high-resolution-timers-windows/) | 15,6 ms por padrão | |
| [qpc] | Microsoft, [Acquiring high-resolution time stamps](https://learn.microsoft.com/windows/win32/sysinfo/acquiring-high-resolution-time-stamps) | Relógio monotônico, custo e erro | |
| [use] | Brendan Gregg, [The USE Method](https://brendangregg.com/usemethod.html) | Uso, saturação, erros | |
| [use-linux] | Gregg, [USE Method: Linux](https://brendangregg.com/USEmethod/use-linux.html) | Comandos | |
| [cpu-engana] | Gregg, [CPU Utilization is Wrong](https://www.brendangregg.com/blog/2017-05-09/cpu-utilization-is-wrong.html) | Espera contada como uso | |
| [psi] | Kernel Linux, [Pressure Stall Information](https://docs.kernel.org/7.3/accounting/psi.html) | `some` e `full` | |
| [wpa] | Microsoft, [CPU Analysis](https://learn.microsoft.com/en-us/windows-hardware/test/wpt/cpu-analysis) | Amostrado, preciso, quem acordou | |
| [ms-tools] | Microsoft, [Choose between tools](https://learn.microsoft.com/en-us/windows/apps/performance/choose-between-tools) | Qual ferramenta usar | |
| [cauda] | Dean e Barroso, The Tail at Scale, pelo [resumo do Adrian Colyer](https://blog.acolyer.org/2015/01/15/the-tail-at-scale/) | Os 63% | |
| [wrong-data] | Mytkowicz e outros, Producing Wrong Data Without Doing Anything Obviously Wrong, pelo [resumo de Cornell](https://cs.cornell.edu/courses/cs6120/2019fa/blog/measurement) | Viés de montagem | |
| [usl] | Gunther, [A General Theory of Computational Scalability](https://arxiv.org/pdf/0808.1431) | Fórmula e pico | |
| [goldberg] | David Goldberg, [What Every Computer Scientist Should Know About Floating-Point Arithmetic](https://docs.oracle.com/cd/E19957-01/806-3568/ncg_goldberg.html) | Arredondamento e cancelamento | |

`[medido]` é o [medir.rs](../scripts/medir.rs) em 23/12/2026, rustc 1.100 com `-O`, três rodadas, numa VM na nuvem com Xeon a 2,1 GHz,
4 CPUs e 15 GB. `[caso]` é o [Call PR 118](https://github.com/ncfcj/call/pull/118).

## Para ir fundo

| Obra | Leia para |
|---|---|
| Hennessy, Patterson e Kozyrakis, *Computer Architecture: A Quantitative Approach*, 7ª ed., 2025 | CPU, hierarquia de memória, SIMD, GPU, paralelismo entre threads |
| Bryant e O'Hallaron, *Computer Systems: A Programmer's Perspective*, 3ª ed. | A ponte entre o código e a máquina: melhor primeiro livro |
| Arpaci-Dusseau, [*Operating Systems: Three Easy Pieces*](https://pages.cs.wisc.edu/~remzi/OSTEP/), gratuito | Processos, memória virtual (18 a 23), concorrência (26 a 34), discos e SSD (36 a 45) |
| Brendan Gregg, *Systems Performance*, 2ª ed. | Método e ferramentas de desempenho em Linux |
| Herlihy e Shavit, *The Art of Multiprocessor Programming* | Travas, estruturas sem trava, provas |
| Paul McKenney, *Is Parallel Programming Hard, And, If So, What Can You Do About It?*, gratuito | Ordem de memória na prática |
| Kleppmann, *Designing Data-Intensive Applications* | Gravação, bancos, dados distribuídos |
| Alex Petrov, *Database Internals* | Árvore B, registro antecipado, recuperação |
| Cormen e outros, *Introduction to Algorithms*; Skiena, *The Algorithm Design Manual* | Algoritmos: o primeiro para a teoria, o segundo para reconhecer o problema |
| Patterson e Hennessy, *Computer Organization and Design* | Fundamentos de hardware para quem começa |
| Mor Harchol-Balter, *Performance Modeling and Design of Computer Systems* | Teoria de filas |
| Agner Fog, [manuais de otimização](https://www.agner.org/optimize/) | Tabelas de instrução e C++ |
| Drepper, as [nove partes](https://lwn.net/Articles/250967/) | Memória a fundo |
| Akenine-Möller e outros, *Real-Time Rendering*; Fabian Giesen, *A trip through the graphics pipeline* | Como a GPU desenha |
