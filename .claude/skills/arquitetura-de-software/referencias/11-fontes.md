# 11. Fontes

Consultadas em 23/12/2026. **Lida** quer dizer que a página (ou uma cópia fiel) foi aberta nesta pesquisa.
**Referência** é livro ou artigo clássico citado pelo conteúdo conhecido, sem conferir página: antes de citar
trecho ou número, abra o original.

## Livros (referência)

| Livro | Para quê |
|---|---|
| Richards e Ford, *Fundamentals of Software Architecture*, 2ª ed., O'Reilly, 2025 | O melhor começo: atributos, estilos, decisão, risco |
| Ford, Richards, Sadalage e Dehghani, *Software Architecture: The Hard Parts*, O'Reilly, 2021 | Dividir e juntar serviços e dados |
| Bass, Clements e Kazman, *Software Architecture in Practice*, 4ª ed., Addison-Wesley, 2021 | Cenários, táticas, avaliação |
| Clements, Kazman e Klein, *Evaluating Software Architectures*, 2001 | ATAM |
| Kleppmann e Riccomini, *Designing Data-Intensive Applications*, 2ª ed., O'Reilly, 2026 | Dados e sistemas distribuídos; o mais importante da lista |
| Newman, *Building Microservices*, 2ª ed., 2021; *Monolith to Microservices*, 2019 | Serviços e como chegar lá |
| Nygard, *Release It!*, 2ª ed., 2018 | Estabilidade em produção |
| Beyer et al., *Site Reliability Engineering*, 2016; *The SRE Workbook*, 2018 | Operação; grátis em sre.google |
| Ford, Parsons, Kua e Sadalage, *Building Evolutionary Architectures*, 2ª ed., 2022 | Funções de aptidão |
| Abbott e Fisher, *The Art of Scalability*, 2ª ed., 2015 | Cubo de escala |
| Gregg, *Systems Performance*, 2ª ed., 2020 | Método USE, medir de verdade |
| Gunther, *Guerrilla Capacity Planning*, 2007 | USL na prática |
| van Steen e Tanenbaum, *Distributed Systems*, 4ª ed., 2023 | Teoria |
| Petrov, *Database Internals*, 2019 | Por dentro dos bancos |
| Hohpe e Woolf, *Enterprise Integration Patterns*, 2003 | Mensageria |

**Por onde começar:** Fundamentals, depois Designing Data-Intensive Applications, depois Release It!.

## Artigos e estudos

| Fonte | Estado |
|---|---|
| [Gunther, *A General Theory of Computational Scalability*](https://arxiv.org/pdf/0808.1431) | Lida |
| [Little's Law as Viewed on Its 50th Anniversary](https://projectproduction.org/journal/reprint-littles-law-as-viewed-on-its-50th-anniversary/) | Lida |
| [Dean e Barroso, *The Tail at Scale*](https://pdos.csail.mit.edu/6.824/papers/tail-dean.pdf) | Lida pelo [resumo de A. Colyer](https://blog.acolyer.org/2015/01/15/the-tail-at-scale/) |
| [McSherry et al., *Scalability! But at what COST?*](https://usenix.org/conference/hotos15/workshop-program/presentation/mcsherry) | Lida pelo [resumo de A. Colyer](https://blog.acolyer.org/2015/06/05/scalability-but-at-what-cost/) e pelo início do artigo |
| [Brewer, *CAP Twelve Years Later*](https://www.infoq.com/articles/cap-twelve-years-later-how-the-rules-have-changed) | Lida |
| [Abadi, *Consistency Tradeoffs* (PACELC)](https://cs.umd.edu/~abadi/papers/abadi-pacelc.pdf) | Lida |
| [Ongaro e Ousterhout, Raft](https://raft.github.io/) | Lida (página) |
| Fischer, Lynch e Paterson, *Impossibility of Distributed Consensus*, 1985 | Referência |
| Lamport, *Time, Clocks, and the Ordering of Events*, 1978 | Referência |
| [Bronson et al., *Metastable Failures*](https://pure.psu.edu/en/publications/metastable-failures-in-distributed-systems/) | Lida pelo [texto de M. Brooker](https://brooker.co.za/blog/2021/05/24/metastable/) |
| [Huang et al., *Metastable Failures in the Wild*](https://www.usenix.org/publications/loginonline/metastable-failures-wild) | Lida (versão da ;login:) |
| [Nishtala et al., *Scaling Memcache at Facebook*](https://www.usenix.org/conference/nsdi13/technical-sessions/presentation/nishtala) | Lida pelas [notas do MIT](https://pdos.csail.mit.edu/6.824/papers/memcache-faq.txt) |
| [Jepsen, NATS 2.12.1](https://jepsen.io/analyses/nats-2.12.1) | Lida |
| [Kleppmann, *How to do distributed locking*](https://martin.kleppmann.com/2016/02/08/how-to-do-distributed-locking.html) | Lida; há [resposta do autor do Redis](https://www.antirez.com/news/101) |
| [Falácias da computação distribuída](https://en.wikipedia.org/wiki/Fallacies_of_distributed_computing) | Lida |

## Normas e documentação

Todas lidas, salvo indicação.

- ISO/IEC 25010:2023: [ficha](https://www.iso.org/standard/78176.html) (não aberta; a norma é paga), lida pelo [resumo da Sonar](https://www.sonarsource.com/resources/library/iso-iec-25010-explained/)
- [C4 model](https://c4model.com/abstractions) · [Modelos de consistência](https://jepsen.io/consistency/models) · [ATAM, SEI](https://www.sei.cmu.edu/documents/2368/2011_015_001_28266.pdf)
- PostgreSQL: [alta disponibilidade](https://www.postgresql.org/docs/19/different-replication-solutions.html) · [partição](https://www.postgresql.org/docs/18/ddl-partitioning.html) · [`NOTIFY`](https://www.postgresql.org/docs/18/sql-notify.html) · [`SKIP LOCKED`](https://www.postgresql.org/docs/18/sql-select.html) · [`synchronous_commit`](https://www.postgresql.org/docs/18/runtime-config-wal.html) · [número de conexões](https://wiki.postgresql.org/wiki/Number_Of_Database_Connections)
- [PgBouncer](https://pgbouncer.org/features) · [NATS básico](https://docs.nats.io/learn/core-nats) · [Redis pub/sub](https://redis.io/docs/latest/develop/pubsub/)
- Google SRE: [cascata](https://sre.google/sre-book/addressing-cascading-failures/) · [sobrecarga](https://sre.google/sre-book/handling-overload/) · [boas práticas](https://sre.google/sre-book/service-best-practices/) · [SLO](https://sre.google/workbook/implementing-slos/)
- AWS: [timeout e retry](https://builder.aws.com/content/3EumjoZascWd1oZiEgL8ORlv3qE/timeouts-retries-and-backoff-with-jitter) · [recusar carga](https://builder.aws.com/content/3Eun1EEyX6p2e3VYNyRLSJzLuMV/using-load-shedding-to-avoid-overload) · [filas](https://builder.aws.com/content/3EuRcgkTP1MI0c7zM8W6HL3WIqA/avoiding-insurmountable-queue-backlogs) · [saúde](https://builder.aws.com/content/3Ev53O39izHCtWLzp4XU6t8PC1O/implementing-health-checks) · [estabilidade estática](https://builder.aws.com/content/3K9SiqiJ369TGkkGzqPM95BuYWI/static-stability-using-availability-zones) · [idempotência](https://builder.aws.com/content/3Ev0BENTyBr0XxzRk5FDZzgNYos/making-retries-safe-with-idempotent-apis) · [células](https://docs.aws.amazon.com/wellarchitected/latest/reducing-scope-of-impact-with-cell-based-architecture/what-is-a-cell-based-architecture.html) · [desastre](https://docs.aws.amazon.com/whitepapers/latest/disaster-recovery-workloads-on-aws/disaster-recovery-options-in-the-cloud.html)
- microservices.io: [outbox](https://microservices.io/patterns/data/transactional-outbox) · [saga](https://microservices.io/patterns/data/saga); Microsoft: [saga](https://learn.microsoft.com/en-us/azure/architecture/patterns/saga) · [modelagem de ameaças](https://learn.microsoft.com/en-us/training/modules/introduction-to-secure-devops/7-understand-threat-modeling)
- LiveKit: [medições](https://docs.livekit.io/transport/self-hosting/benchmark/) · Cloudflare: [réplicas do túnel](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/configure-tunnels/tunnel-availability/)

## Relatos e textos

Todos lidos, salvo indicação.

- Fowler: [MonolithFirst](https://www.martinfowler.com/bliki/MonolithFirst.html) · [pré-requisitos](https://martinfowler.com/bliki/MicroservicePrerequisites.html) · [prêmio](https://martinfowler.com/bliki/MicroservicePremium.html) · [eventos](https://www.martinfowler.com/articles/201701-event-driven.html) · [ParallelChange](https://www.martinfowler.com/bliki/ParallelChange.html) · [StranglerFig](https://www.martinfowler.com/bliki/StranglerFigApplication.html) · [Conway](https://www.martinfowler.com/bliki/ConwaysLaw.html) · [ADR](https://martinfowler.com/bliki/ArchitectureDecisionRecord.html)
- [Nygard, *Documenting Architecture Decisions*](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions) · [cubo de escala](https://en.wikipedia.org/wiki/Scale_cube) · [números de latência](https://gist.github.com/jboner/2841832)
- Discord: [5 milhões de usuários](https://discord.com/blog/how-discord-scaled-elixir-to-5-000-000-concurrent-users) · [servidores gigantes](https://discord.com/blog/maxjourney-pushing-discords-limits-with-a-million-plus-online-users-in-a-single-server) · [trilhões de mensagens](https://discord.com/blog/how-discord-stores-trillions-of-messages) · [voz](https://discord.com/blog/how-discord-handles-two-and-half-million-concurrent-voice-users-using-webrtc) · [voz na borda](https://discord.com/blog/how-we-moved-discord-voice-to-the-edge)
- [Slack, tempo real](https://slack.engineering/real-time-messaging/) · [LiveKit, malha](https://livekit.com/blog/scaling-webrtc-with-distributed-mesh) · [Jitsi, cascata](https://webrtchacks.com/sfu-cascading/) · [Cloudflare Calls](https://www.blog.cloudflare.com/cloudflare-calls-anycast-webrtc) · [Phoenix, 2 milhões](https://phoenixframework.org/blog/the-road-to-2-million-websocket-connections)
- [Notion, sharding](https://notion.com/blog/sharding-postgres-at-notion) · [Stripe, migrações](https://stripe.com/en-gb/blog/online-migrations) · [Shopify](https://shopify.engineering/shopify-monolith) · Figma: [original](https://www.figma.com/blog/how-figmas-databases-team-lived-to-tell-the-scale/) · [resumo de S. Willison](https://simonwillison.net/2024/Mar/14/how-figmas-databases-team-lived-to-tell-the-scale)
- Stack Overflow: [2016](https://nickcraver.com/blog/2016/02/17/stack-overflow-the-architecture-2016-edition/) · [2022](https://www.datacenterdynamics.com/en/news/stack-overflow-still-on-prem-runs-qa-platform-off-just-nine-servers/) · Prime Video, pela [The New Stack](https://thenewstack.io/return-of-the-monolith-amazon-dumps-microservices-for-video-monitoring/)
- `LISTEN/NOTIFY`: [Recall.ai](https://recall.ai/blog/postgres-listen-notify-does-not-scale) · [DBOS](https://dbos.dev/blog/postgres-listen-notify-scalability) · [lista do Postgres sobre o 19](https://www.postgresql.org/message-id/amop9PA1KhlY0S0z%40momjian.us)

## Onde as fontes discordam

- **Monólito primeiro?** Fowler diz que sim; no próprio site dele, Stefan Tilkov defende o contrário quando as
  [fronteiras já são conhecidas](https://www.martinfowler.com/articles/dont-start-monolith.html), num
  sistema grande. Os dois concordam que, sem conhecer o domínio, dividir cedo dá errado.
- **`NOTIFY` no Postgres 19:** a Recall.ai diz que o gargalo foi removido; a DBOS diz que a trava continua e
  que só melhorou o caso de muitos canais. As [notas da versão](https://www.postgresql.org/docs/19/release-19.html)
  (19/11/2026) falam em acordar só quem ouve, e nada sobre a trava. Meça. O Call roda no 17.
- **Redlock:** Kleppmann considera inseguro para correção; o autor do Redis discorda.
- **Disjuntor:** a AWS prefere limitar as repetições localmente; *Release It!* o recomenda.
