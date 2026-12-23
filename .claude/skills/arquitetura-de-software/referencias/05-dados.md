# 5. Dados: do Postgres único ao particionado

Sumário: [a escada](#a-escada) · [conexões](#conexões) · [réplicas](#réplicas) · [partição](#partição-de-tabela) ·
[sharding](#sharding) · [cache](#cache) · [publicar e gravar](#gravar-e-publicar-sem-perder) ·
[filas](#filas) · [sagas](#transação-entre-serviços) · [arquivos](#arquivos) · [outro banco](#trocar-de-banco)

## A escada

Suba um degrau só quando o anterior acabou, com prova. Cada um custa mais que todos os de baixo.

1. **Consulta e índice.** `pg_stat_statements` ordenado por tempo total; `EXPLAIN (ANALYZE, BUFFERS)`.
2. **Uso da conexão.** Transação curta, sem chamada externa dentro, sem N+1.
3. **Configuração e máquina.** Memória para o conjunto quente caber em cache; SSD; autovacuum em dia.
4. **Tirar do banco o que não é dele:** arquivos, logs, métricas, presença.
5. **Cache** do que é lido muito e muda pouco.
6. **Réplica de leitura**, para leitura que aceita atraso.
7. **Partição de tabela**, sobretudo por tempo, para apagar sem dor.
8. **Dividir por função:** grupos de tabelas em bancos diferentes.
9. **Sharding.** Último degrau.

A Figma subiu mais ou menos nessa ordem: máquina maior, réplicas, cerca de uma dúzia de bancos por
função e, por fim, sharding, com crescimento de ~100× desde 2020. [relato]

## Conexões

- Cada conexão do Postgres é um processo. O ótimo de conexões **ativas** é pequeno; a fórmula do wiki,
  `(núcleos × 2) + discos efetivos`, é ponto de partida: conte núcleos **físicos**, e discos ≈ 0 se os dados quentes
  cabem na memória. O próprio wiki avisa que não foi analisada para SSD. [norma: wiki do Postgres] Passar do joelho piora vazão **e** latência.
- **O limite é a soma dos pools.** Dez instâncias com 20 conexões são 200. Escalar o app derruba o banco.
- **PgBouncer** em modo transação deixa muitos clientes dividirem poucas conexões, mas quebra o que
  depende da sessão: `LISTEN`, `SET`, trava consultiva de sessão, `PREPARE` por SQL. Comando preparado
  pelo protocolo funciona com `max_prepared_statements` diferente de zero. [norma: pgbouncer.org]

## Réplicas

| Tipo | Para quê | Atenção |
|---|---|---|
| Física, assíncrona | Leitura e reserva | Na queda, perde o que não chegou; leitura atrasada |
| Física, síncrona | Não perder escrita confirmada | Cada commit espera; com **uma** só réplica síncrona, ela fora trava as escritas |
| Lógica | Parte das tabelas, troca de versão, outro banco | Não leva DDL; acompanhe o atraso |

- `synchronous_commit = off` não corrompe, mas perde as últimas transações numa queda. Pode valer para
  dado descartável, por transação. [norma]
- **Réplica não é backup.** O `DELETE` errado chega nela em milissegundos.
- **Troca automática** exige quem decida (maioria) e quem **impeça o antigo de escrever** (fencing). O
  Postgres não traz isso pronto; Patroni com etcd é o caminho usual. Troca manual e ensaiada costuma ser
  a escolha certa para equipe pequena. [julgamento]

## Partição de tabela

Vale quando a tabela passa da memória do servidor, pela regra geral da documentação. [norma: Postgres]
O maior ganho prático é apagar por prazo: `DROP` de uma partição é rápido e não deixa lixo para o
`VACUUM`; `DELETE` em massa deixa. **Cuidado com a trava:** `DROP` e `DETACH` simples pedem `ACCESS EXCLUSIVE`
na tabela-mãe, e uma consulta longa põe todos na fila atrás deles. Use `DETACH PARTITION ... CONCURRENTLY`,
depois `DROP`, com `lock_timeout` curto. [norma]

Preço: chave primária e únicas precisam conter a coluna de partição; consulta sem ela lê todas as
partições; e partições demais pesam no planejamento.

## Sharding

Dividir as linhas entre bancos. Quase tudo que o banco fazia de graça passa a ser seu.

**A chave decide tudo.** Boa chave: está em quase toda consulta, espalha a carga, e o que precisa da
mesma transação cai junto. Exemplos: Notion usa o espaço de trabalho; Discord, canal mais janela de
tempo. [relatos]

- **Partição quente:** a média esconde um canal gigante. Tenha plano para a chave que não cabe.
- **Muitos shards lógicos em poucos físicos.** Notion criou 480 lógicos em 32 bancos, porque 480 divide
  por muita coisa e deixa crescer em passos pequenos. Mudar de físico é mover; mudar o número de lógicos
  é refazer. [relato]
- **`hash(chave) mod N` com N de máquinas é armadilha:** mudar N move quase tudo. Use tabela de
  lógico para físico, ou hash consistente.
- Consulta entre shards vira espalhar e juntar, e herda a cauda do pior.
- Id gerado sem coordenação (UUIDv7, Snowflake) desde o começo poupa dor.

Notion diz que deveria ter feito antes, porque fazer com o banco já sufocado limitou as opções. Não quer
dizer "faça agora": quer dizer **escolha a chave e guarde-a em todas as tabelas cedo**, que é barato.

## Cache

Antes: a consulta já está boa? O dado tolera ficar velho, e por quanto tempo? Quem apaga?

- **Padrão:** ler do cache; se faltar, ler do banco e gravar com prazo. Ao escrever, grave no banco e
  **apague** a chave, em vez de atualizá-la: duas escritas concorrentes podem chegar ao cache na ordem
  inversa. [estudo: Memcache no Facebook, 2013] Sobra uma corrida: quem leu o velho antes da remoção pode
  gravá-lo depois. O prazo limita o dano; *lease* ou versão no valor o elimina.
- **Estouro da manada:** a chave popular vence e todos vão ao banco. Remédios: um só busca e os outros
  esperam (*single flight*; o Discord faz isso num serviço em Rust na frente do banco), prazo com sorteio,
  ou servir o velho enquanto renova.
- **Partida fria:** se o banco não aguenta sem o cache, o cache é **obrigatório** e a queda dele derruba
  tudo. Teste com ele vazio.
- **Cache no processo** é o mais rápido e o mais simples, mas cada instância tem o seu.
- Dado que nunca muda, com id no endereço, é o melhor cache: não há o que invalidar.

## Gravar e publicar sem perder

Gravar no banco e avisar os outros são duas operações. Entre elas, o processo pode morrer.

**Outbox transacional** [norma: microservices.io]: na mesma transação, grave o dado **e** uma linha na
tabela de saída. Um repassador lê a tabela e publica, repetindo até conseguir. Quem recebe precisa ser
idempotente, porque a repetição duplica.

Quando **não** precisa: se o aviso é só um apressador e quem recebe consegue achar o que perdeu na fonte.
É o caso do chat que grava primeiro, avisa depois e recarrega o histórico ao reconectar. Nesse caso, falta
só garantir que o cliente **percebe** a perda.

CDC (ler o WAL, como o Debezium) é a outbox sem tabela: menos código, mais operação, e expõe o esquema
interno se não houver tradução.

## Filas

- Postgres dá uma boa fila até volumes grandes: `SELECT ... FOR UPDATE SKIP LOCKED` foi feito para tabela
  com vários consumidores [norma], e o trabalho entra na mesma transação do dado. Comece por aí.
- **Toda fila tem limite, prazo e destino para o que falha sempre** (*dead letter*, com alerta).
- Alerte pela **idade do item mais velho**, não pelo tamanho.
- Depois de uma hora parada, recuperar em uma hora exige **o dobro** da capacidade. [relato: AWS]
- Em tempo real, com atraso acumulado, atenda primeiro o **novo** e deixe o velho à parte.

| Precisa de | Considere |
|---|---|
| Trabalho em segundo plano, volume modesto | Postgres com `SKIP LOCKED` |
| Aviso rápido, perda aceitável | NATS básico, Redis pub/sub, `LISTEN/NOTIFY` ([cap. 7](07-tempo-real.md)) |
| Guardar, reler, vários leitores | NATS JetStream, Redis Streams, Kafka |
| Volume muito alto e ecossistema de dados | Kafka ou compatível |

Leia a letra pequena da durabilidade. A Jepsen mostrou que o JetStream 2.12.1, por padrão, confirma antes
de gravar no disco (sincroniza a cada ~2 min) e pode perder escritas confirmadas se vários
nós caem quase juntos, ou se um cai durante uma pausa ou partição. `sync_interval: always` ataca **essa** causa
e custa vazão; não resolve os casos de arquivo corrompido, abertos na data do relatório. [estudo, dez/2025;
confira a versão atual]

## Transação entre serviços

Primeiro, tente não ter: junte as duas partes. Se não der, **saga**: sequência de transações locais, cada
uma com uma compensação. [norma: microservices.io; Microsoft]

- **Orquestrada:** um coordenador guarda o estado e manda. Prefira a partir de três passos.
- **Coreografada:** cada um reage ao evento do outro. Simples com dois, labirinto com cinco.
- Identifique o **ponto sem volta**. Antes dele, tudo se compensa; depois, tudo se repete até dar certo.
- Não há isolamento: outros veem o meio do caminho. Mostre "pendente", não finja que terminou.

Coordenação em duas fases (2PC) dá atomicidade e trava recursos se o coordenador cair. Evite pela internet.

## Arquivos

- No banco: poucos e pequenos (dezenas de KB), que precisam da transação e do backup juntos.
- Disco local: simples, prende a uma máquina, e o backup é por sua conta.
- Armazenamento de objetos: quando há mais de uma máquina ou muito volume. Deixe o cliente enviar e baixar
  direto, com endereço assinado, para o arquivo não passar pelo app.

Grave o arquivo antes da linha que aponta para ele; faxina periódica apaga os órfãos. O contrário deixa
link quebrado.

## Trocar de banco

Troque quando o **modelo de acesso** não cabe, não porque o atual está lento por falta de índice. O Discord
foi do Cassandra ao ScyllaDB com trilhões de mensagens; com milhões, o Postgres nem percebe. Some o custo
de operar mais um banco: backup, atualização, monitoração e alguém que o entenda.
