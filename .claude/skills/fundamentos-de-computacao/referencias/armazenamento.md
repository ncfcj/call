# Armazenamento: SSD, sistema de arquivos e durabilidade

Sumário: 1. Como um SSD funciona · 2. O que isso causa · 3. O caminho de uma gravação · 4. Durabilidade ·
5. Gravar sem corromper · 6. Ler rápido · 7. Banco de dados · 8. Regras práticas

## 1. Como um SSD funciona

- A memória flash lê e grava em **páginas** (de poucos KB, 16 é comum [livro]) e só apaga em **blocos** inteiros, de 1 a 8 MB nos
  atuais [spdk]. Uma página gravada não pode ser reescrita: é preciso apagar o bloco.
- O controlador resolve com um **mapa**: cada gravação vai para um lugar novo e o antigo vira lixo.
- A **coleta de lixo** junta as páginas válidas de um bloco, copia para outro e apaga. Compete com o seu
  trabalho.
- O paralelismo vem de muitos **chips** ao mesmo tempo. Um pedido por vez usa um só.

| Célula | Bits | Ler | Gravar | Apagar |
|---|---|---|---|---|
| SLC | 1 | 20 a 25 µs | 50 a 200 µs | 2 a 5 ms |
| MLC | 2 | 40 a 110 µs | 0,4 a 1,5 ms | 5 a 10 ms |
| TLC | 3 | 66 a 170 µs | 0,8 a 2 ms | 10 a 15 ms |
| QLC | 4 | 120 a 200 µs | 2 a 3 ms | 15 a 20 ms |

[flash-survey]. Cada bit a mais por célula custa perto de dez vezes menos ciclos de vida, na mesma fonte.

## 2. O que isso causa

- **Gravar parece mais rápido que ler.** A gravação para na memória do controlador (8 a 27 µs em média nos SSDs
  de servidor); a leitura espera o chip (58 a 126 µs). [ssd-iq]
- **Rápido no começo, lento depois.** SSDs de consumo gravam primeiro numa parte em modo de 1 bit. Quando ela
  enche, cai para a velocidade da célula real: um 870 QVO de 1 TB foi de 490 para 80 MB/s depois de uns 42 GB,
  abaixo de um disco rígido. [qlc] Teste curto não mostra.
- **A cauda é longa.** Dois SSDs de servidor com média de 10 µs tiveram p99,9 de **9 a 11 ms**. [ssd-iq]
- **Gravação aleatória se multiplica.** O SSD gravou por dentro de 1,9 a 6,5 vezes o que recebeu, com gravação
  aleatória uniforme. [ssd-iq] Isso gasta vida e banda.
- **Cheio fica lento.** Deixe 10% a 20% livres e confira se o TRIM está ativo.
- **Fila funda é vazão, não velocidade por pedido.** Um pedido de 4 KB por vez, a 80 µs, dá uns 50 MB/s num SSD
  de 7.000 MB/s [conta]. O número da caixa exige muitos pedidos ao mesmo tempo, ou blocos grandes.

**Disco rígido:** mover a cabeça leva perto de 10 ms. Umas 100 operações aleatórias por segundo, e 100 a 250 MB/s em
sequência. Ainda bom para cópia de segurança e log.

## 3. O caminho de uma gravação

```
seu buffer  →  buffer da linguagem  →  cache de páginas do sistema  →  memória do SSD  →  flash
            flush()                  fsync()                                 (proteção de energia)
```

- `write` volta quando os dados estão no **cache de páginas**. Medido com 4 KiB numa VM na nuvem: 6 a 8 µs até aqui, 59 a 98
  µs para regravar e confirmar, e **145 a 190 µs** se o arquivo cresce, porque os metadados também são confirmados. [medido]
- `flush()` da linguagem **não** é `fsync`. Ele só entrega ao sistema.
- O sistema grava depois. No Windows, uma tarefa passa a cada segundo e leva um oitavo do que está pendente.
  [win-cache]
- **Fechar o arquivo não garante nada** no disco. [win-flush]
- Ler de novo costuma vir da RAM. **"Memória livre baixa" por causa de cache é saudável.**

Se o **programa** cai, o que passou por `write` sobrevive. Se a **máquina** cai, só o que passou por `fsync`.

## 4. Durabilidade

`fsync` (Linux) ou `FlushFileBuffers` (Windows) pede que o dado chegue ao meio permanente. O preço depende de o SSD
ter **capacitores de proteção de energia**, que permitem confirmar com o dado ainda na memória dele:

| SSD | `fsync` médio, 16 KB |
|---|---|
| Samsung PM9A3, servidor, com proteção | 1,6 µs |
| Intel D7-P5520, servidor, com proteção | 12,4 µs |
| Crucial T500, consumo (o fabricante anuncia proteção) | 891 µs |
| Samsung 990 Pro, consumo | 2.974 µs |

[fsync-lat]. O teste usou O_DIRECT: o dado já tinha ido para o SSD, e o número é só o da confirmação. Numa gravação comum, some o
envio, de 8 a 27 µs em SSD de servidor [ssd-iq]. A gravação durável completa fica em **dezenas de µs com proteção e perto de 1 a 3 ms
sem ela**. Para banco de dados é o número que importa, e não aparece na propaganda. Com gravações de 2 MB, o PM9A3 levou 139 µs.

Armadilhas:

- **`fsync` que falha não pode ser só repetido.** Em ext4, XFS e Btrfs, a página é marcada como limpa mesmo sem ter
  ido para o disco; a segunda chamada "dá certo" e o dado sumiu. [fsync-falha] Trate como erro grave: pare, avise e
  recupere do registro.
- **A pasta também precisa de `fsync`** no Linux, para o nome de um arquivo novo ou renomeado sobreviver. [sqlite]
- **`fdatasync`** pula metadados que não mudam a leitura (hora, por exemplo) e costuma custar menos.
- **Máquina virtual e adaptador USB** podem confirmar sem ter gravado. Cópia de segurança é a única proteção, e só
  vale depois de restaurada uma vez.
- No Windows, `FILE_FLAG_NO_BUFFERING` pula o cache do sistema, mas só `FILE_FLAG_WRITE_THROUGH` ou
  `FlushFileBuffers` mandam o disco esvaziar o dele. [nobuf] [win-flush]

## 5. Gravar sem corromper

**Arquivo pequeno (configuração, sessão): grave ao lado e troque.**

1. Escreva em `arquivo.tmp`, na **mesma pasta**.
2. `fsync` no temporário.
3. Renomeie por cima do original. Quem lê vê o velho ou o novo, nunca a metade.
4. No Linux, `fsync` na pasta.

Sem o passo 2, uma queda pode deixar o nome novo com conteúdo vazio.

**Arquivo que cresce (log, eventos): só acrescente.** Cada registro com tamanho e soma de verificação. Ao abrir,
descarte o final incompleto.

**Estado que muda no lugar: registre antes** (write-ahead log). Escreva a intenção, confirme, altere, e só depois
descarte. É o que PostgreSQL e SQLite fazem. Precisou disso? Use um deles.

**Vários processos:** trava de arquivo ou, melhor, um dono só.

## 6. Ler rápido

- Blocos de 64 KiB a 1 MiB para sequência. Sempre com buffer.
- Vários pedidos ao mesmo tempo quando são independentes: threads, `io_uring`, IOCP. O `io_uring` entrega um lote
  inteiro numa chamada, e as respostas voltam **fora de ordem**. [io_uring]
- Leia só o necessário: índice no começo do arquivo, dados em colunas, compressão. Descomprimir com LZ4 ou zstd
  costuma ser mais rápido que ler o que faltou comprimir.
- **Milhares de arquivos pequenos** custam mais que um grande: cada um tem abertura, permissão e, no Windows, o
  antivírus.
- Primeira leitura (fria) e segunda (quente) são testes diferentes. Diga qual mediu.
- No WSL2, acessar `/mnt/c` atravessa a fronteira para o Windows em cada operação. Deixe os arquivos do servidor
  no disco do próprio Linux. [wsl-fs]

## 7. Banco de dados

- Cada `COMMIT` durável é, no mínimo, um `fsync` do registro. Num SSD de consumo com 3 ms, uma conexão sozinha faz
  umas 300 por segundo. [conta]
- Saídas, em ordem: **agrupar** operações numa transação; deixar o banco juntar confirmações de várias conexões;
  SSD com proteção de energia; e só em dado que pode sumir, confirmação assíncrona.
- Não confunda os dois botões do PostgreSQL: `synchronous_commit=off` pode **perder** as últimas transações numa
  queda, sem corromper; `fsync=off` pode **corromper** o banco. [pg-async]
- O índice acelera a leitura e custa em cada gravação. O banco lê páginas de 8 KB (PostgreSQL), então linhas
  usadas juntas devem morar juntas.
- Arquivo grande (imagem, vídeo) fica em pasta ou armazenamento de objetos; no banco, só o endereço e o resumo.

**Banco lento com CPU parada:** separe os três casos antes de comprar SSD. Em `pg_stat_activity`, no pico, veja em que cada conexão
espera [pg-stats]:

| `wait_event_type` e `wait_event` | Causa | Saída |
|---|---|---|
| `IO`, `WalSync` ou `WalWrite` | Disco confirmando | Agrupar, depois SSD com proteção |
| `Lock` | Uma transação espera outra | Transação curta, ordem fixa |
| Poucas conexões ativas e pedidos parados no programa | Conjunto de conexões pequeno ou preso | Achar quem segura a conexão |

Meça o disco com `pg_test_fsync` **na pasta do banco e dentro do mesmo ambiente** (WSL2, contêiner).

## 8. Regras práticas

- Defina antes: **quanto pode ser perdido** numa queda? Nada, um segundo, um dia? Isso escolhe o projeto.
- Thread com prazo nunca toca no disco, nem para log: mande para outra por fila limitada.
- Trate disco cheio. Ele acontece, e costuma ser o log.
- Limite e gire logs, anexos e temporários desde o primeiro dia.
- Teste as **duas** quedas. Matar o processo testa registro pela metade, mas não testa `fsync`, porque o cache do sistema
  sobrevive. Para durabilidade, corte a energia de uma máquina de teste ou use um disco simulado que descarta o que não foi
  confirmado (`dm-flakey`, `dm-log-writes`).
