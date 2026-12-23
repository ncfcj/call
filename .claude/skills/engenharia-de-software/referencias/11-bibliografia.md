# 11. Bibliografia

Pesquisa de 23/12/2026. **Como foi lido:** os livros não foram lidos na íntegra para esta skill. O conteúdo
vem de artigos dos próprios autores, trechos abertos, resumos e do conhecimento geral sobre eles. Artigos e
páginas com link foram consultados na data acima, alguns por resumo de terceiros, indicado. Para citar um
livro ao pé da letra, abra o livro.

## Livros, e para que servem

| Livro | Autor, ano | Procure nele |
|---|---|---|
| The Mythical Man-Month (ed. de 1995) | Frederick Brooks, 1975 | Prazo, equipe, integridade conceitual, "No Silver Bullet" |
| The Pragmatic Programmer, 2ª ed. | Hunt e Thomas, 1999 e 2019 | Hábitos, DRY, tiro traçante, contratos |
| Domain-Driven Design | Eric Evans, 2003 | Linguagem ubíqua, contextos, agregados |
| Implementing Domain-Driven Design | Vaughn Vernon, 2013 | DDD na prática, desenho de agregados |
| Clean Architecture | Robert C. Martin, 2017 | Regra das dependências, princípios de componentes |
| Clean Code | Robert C. Martin, 2008 | Nomes e funções. Ler junto com o debate abaixo |
| A Philosophy of Software Design, 2ª ed. | John Ousterhout, 2018 e 2021 | Complexidade, módulos profundos |
| Refactoring, 2ª ed. | Martin Fowler, 1999 e 2018 | Cheiros e catálogo de refatorações |
| Tidy First? | Kent Beck, 2023 | Quando arrumar, separar estrutura de comportamento |
| Working Effectively with Legacy Code | Michael Feathers, 2004 | Código sem teste, emendas |
| Unit Testing: Principles, Practices, and Patterns | Vladimir Khorikov, 2020 | O que faz um teste valer |
| Test-Driven Development: By Example | Kent Beck, 2002 | O ciclo do TDD |
| Growing Object-Oriented Software, Guided by Tests | Freeman e Pryce, 2009 | Dublês, esqueleto que anda |
| Software Engineering at Google | Winters, Manshreck e Wright, 2020 | Tempo, escala, revisão, testes. [Aberto na web](https://abseil.io/resources/swe-book/html/toc.html) |
| Code Complete, 2ª ed. | Steve McConnell, 2004 | Construção em detalhe |
| Software Estimation | Steve McConnell, 2006 | Técnicas de estimativa |
| Accelerate | Forsgren, Humble e Kim, 2018 | Desempenho de entrega |
| Continuous Delivery | Humble e Farley, 2010 | Publicação automática |
| Release It!, 2ª ed. | Michael Nygard, 2007 e 2018 | Sobreviver em produção |
| Site Reliability Engineering | Google, 2016 | Operação, análise de incidente. [Aberto na web](https://sre.google/sre-book/table-of-contents/) |
| Debugging | David Agans, 2002 | As nove regras |
| Peopleware, 3ª ed. | DeMarco e Lister, 1987 e 2013 | Pessoas e ambiente |
| Thinking, Fast and Slow | Daniel Kahneman, 2011 | Vieses, visão de fora nas estimativas |
| The Leprechauns of Software Engineering | Laurent Bossavit, 2015 | Mitos da área |

## Fontes por capítulo

**01. Decidir**
- Bezos, cartas aos acionistas de 2015 (portas de mão única e dupla) e [de 2016](https://www.aboutamazon.com/news/company-news/2016-letter-to-shareholders) (processo leve e 70% da informação).
- Nygard, [Documenting Architecture Decisions](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions), 2011.
- Klein, "Performing a Project Premortem", *Harvard Business Review*, 09/2007. Cita Mitchell, Russo e Pennington, 1989.

**02. Requisitos e domínio**
- Evans, [DDD Reference](https://domainlanguage.com/wp-content/uploads/2016/05/DDD_Reference_2015-03.pdf), 2015: definições de todos os padrões, aberto.
- Vernon, [Effective Aggregate Design, parte 1](https://www.dddcommunity.org/wp-content/uploads/files/pdf_articles/Vernon_2011_1.pdf), 2011 (há partes 2 e 3).
- Fowler, [Yagni](https://martinfowler.com/bliki/Yagni.html): os quatro custos e o dado de Kohavi e outros.
- Brooks, [No Silver Bullet](https://worrydream.com/refs/Brooks_1986_-_No_Silver_Bullet.pdf), 1986.

**03. Módulos e dependências**
- Parnas, [On the Criteria To Be Used in Decomposing Systems into Modules](https://cse.sc.edu/~mgv/csce330f24/ParnasCriteria.pdf), 1972.
- Martin, [The Clean Architecture](https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html), 2012.
- [Métricas de pacote](https://en.wikipedia.org/wiki/Software_package_metrics): fórmulas de I, A e D.
- Ousterhout, [princípios e sinais ruins](https://yingang.github.io/aposd-zh/en/summary.html) (resumo de terceiros).
- Moseley e Marks, "Out of the Tar Pit", 2006 ([resumo](https://kmdouglass.github.io/posts/summary-out-of-the-tar-pit)).
- Metz, [The Wrong Abstraction](https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction), 2016.
- [Lei de Hyrum](https://www.hyrumslaw.com/).

**04. Código**
- Yuan e outros, [Simple Testing Can Prevent Most Critical Failures](https://www.usenix.org/conference/osdi14/technical-sessions/presentation/yuan), OSDI 2014 ([resumo com os números](https://blog.acolyer.org/2016/10/06/simple-testing-can-prevent-most-critical-failures/)).
- King, "Parse, don't validate", 2019.
- Knuth, "Structured Programming with go to Statements", 1974, p. 268 ([notas](https://bajamircea.github.io/review/book/2019/01/18/premature-optimisation.html)).
- Saltzer e Schroeder, "The Protection of Information in Computer Systems", 1975 ([resumo dos princípios](https://srtate.github.io/old/495.s15/DWagner-DesignPrinciples.pdf)).

**05. Testes**
- *Software Engineering at Google*, capítulos [11](https://abseil.io/resources/swe-book/html/ch11.html) e [12](https://abseil.io/resources/swe-book/html/ch12.html).
- Nagappan e outros, [Realizing quality improvement through test driven development](https://doi.org/10.1007/s10664-008-9062-z), 2008.
- Fucci e outros, [A Dissection of the Test-Driven Development Process](https://arxiv.org/abs/1611.05994), 2016.
- Inozemtseva e Holmes, [Coverage Is Not Strongly Correlated with Test Suite Effectiveness](https://cs.ubc.ca/~rtholmes/papers/icse_2014_inozemtseva.pdf), 2014.
- Petrović e outros, [Does Mutation Testing Improve Testing Practices?](https://arxiv.org/abs/2103.07189), 2021.
- Luo e outros, [An Empirical Analysis of Flaky Tests](https://huang.isis.vanderbilt.edu/cs8395/paper/flakytest.pdf), 2014.

**06. Mudar o que existe**
- Fowler, [Workflows of Refactoring](https://martinfowler.com/articles/workflowsOfRefactoring/fallback.html), [Technical Debt](https://martinfowler.com/bliki/TechnicalDebt.html), [Technical Debt Quadrant](https://martinfowler.com/bliki/TechnicalDebtQuadrant.html).
- Sato, em martinfowler.com, [Parallel Change](https://martinfowler.com/bliki/ParallelChange.html).
- [Resumo de *Working Effectively with Legacy Code*](https://understandlegacycode.com/blog/key-points-of-working-effectively-with-legacy-code/) (de terceiros).

**07. Depurar e incidentes**
- Wheeler, [resenha de *Debugging*](https://dwheeler.com/essays/debugging-agans.html), com as nove regras.
- Google, [Postmortem Culture](https://sre.google/sre-book/postmortem-culture/).

**08. Planejar, revisar e entregar**
- Google, [Engineering Practices](https://google.github.io/eng-practices/): [critério de revisão](https://google.github.io/eng-practices/review/reviewer/standard.html) e [mudanças pequenas](https://google.github.io/eng-practices/review/developer/small-cls.html).
- Bacchelli e Bird, [Expectations, Outcomes, and Challenges of Modern Code Review](https://web.eecs.umich.edu/~weimerw/2018-481/readings/codereview.pdf), 2013.
- SmartBear, [Best Practices for Code Review](https://smartbear.com/learn/code-review/best-practices-for-peer-code-review/) (vende ferramenta de revisão).
- DORA: [medidas](https://dora.dev/guides/dora-metrics/), [lotes pequenos](https://dora.dev/capabilities/working-in-small-batches/), [integração no principal](https://dora.dev/capabilities/trunk-based-development/), [relatório de 2025](https://cloud.google.com/blog/products/ai-machine-learning/announcing-the-2025-dora-report).
- Flyvbjerg e outros, [The Empirical Reality of IT Project Cost Overruns](https://arxiv.org/abs/2210.01573), 2022.
- Jørgensen, [apresentação sobre estimativas](https://cms.simula.no/sites/default/files/publications/files/ey-riga-jorgensen-march12.pdf), com o experimento de ancoragem.
- METR, [estudo de 2025](https://metr.org/blog/2025-07-10-early-2025-ai-experienced-os-dev-study/) e [atualização de 02/2026](https://metr.org/blog/2026-02-24-uplift-update/).

**09. Conflitos e mitos**
- [Debate entre Ousterhout e Martin](https://github.com/johnousterhout/aposd-vs-clean-code), 2024 e 2025.
- Menzies e outros, [Are Delayed Issues Harder to Resolve?](https://arxiv.org/abs/1609.04886), 2016.
- Nichols, [análise do SEI sobre produtividade individual](https://www.sei.cmu.edu/blog/programmer-moneyball-challenging-the-myth-of-individual-programmer-productivity), 2020.
- Bossavit, [capítulo sobre o cone da incerteza](https://leanpub.com/read/leprechauns/leanpub-auto-chapter-2-the-cone-of-uncertainty).

**As leis em uma linha (09, seção 4), pela origem**
- Brooks, *The Mythical Man-Month*, 1975. Conway, "How Do Committees Invent?", 1968. Gall, *Systemantics*, 1975.
- Goodhart, artigo sobre política monetária, 1975. Hofstadter, *Gödel, Escher, Bach*, 1979. Parkinson, *The Economist*, 1955.
- Postel, RFC 761, 1980. Lehman, "Programs, Life Cycles, and Laws of Software Evolution", 1980.
- Kernighan e Plauger, *The Elements of Programming Style*, 1974. Chesterton, *The Thing*, 1929.

## Manter esta skill

- Números de estudos e de empresas envelhecem. Ao usar um para decidir, abra a fonte.
- Afirmação nova entra com origem e marca do nível de prova.
- Caso novo do projeto vai para o capítulo 10, curto, com o que copiar e o que evitar.
- Item de checklist que nunca muda uma decisão deve sair.
- O `SKILL.md` pode ter cópias fora deste repositório. A versão daqui é a que vale.
