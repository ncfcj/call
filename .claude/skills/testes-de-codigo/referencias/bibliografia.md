# Bibliografia

As páginas, artigos e documentos com endereço nos capítulos foram consultados na pesquisa de 23/12/2026. Dos livros abaixo, só o do Google foi consultado no próprio texto, que está aberto na internet. As ideias dos outros vêm do que os autores publicam de graça, de resumos e do conhecimento geral da área: antes de citar um deles numa discussão, confira no livro. Não há trechos copiados.

## Se for ler um só

*Unit Testing: Principles, Practices, and Patterns*, de Vladimir Khorikov (2020). É o que melhor responde "este teste vale a pena?".

## Livros

| Livro | Para quê |
|---|---|
| Vladimir Khorikov, *Unit Testing: Principles, Practices, and Patterns* (2020) | As quatro qualidades, quando usar dublê, integração com banco |
| Winters, Manshreck e Wright, *Software Engineering at Google* (2020), capítulos 11 a 14 | Testes em grande escala, tamanhos, dublês. Aberto: https://abseil.io/resources/swe-book |
| Kent Beck, *Test-Driven Development: By Example* (2002) | O ciclo de passos pequenos |
| Freeman e Pryce, *Growing Object-Oriented Software, Guided by Tests* (2009) | Dublê do que é seu, teste como guia do desenho |
| Gerard Meszaros, *xUnit Test Patterns* (2007) | Nomes e catálogo: tipos de dublê, sinais de teste ruim |
| Michael Feathers, *Working Effectively with Legacy Code* (2004) | Pôr teste onde não há: costuras e caracterização |
| Maurício Aniche, *Effective Software Testing* (2022) | Escolher casos de forma sistemática. O autor é brasileiro |
| Glenford Myers, *The Art of Software Testing* (1979; 3ª edição, 2011) | O clássico: testar para achar erro, partição e limite |
| Ammann e Offutt, *Introduction to Software Testing* (2ª edição, 2016) | A teoria dos critérios de cobertura e da mutação |
| Humble e Farley, *Continuous Delivery* (2010) | O caminho do commit até a produção |
| Lisa Crispin e Janet Gregory, *Agile Testing* (2009) | Quem testa o quê numa equipe, teste exploratório |
| Zeller e outros, *The Fuzzing Book* | Fuzzing com código para rodar. Aberto: https://www.fuzzingbook.org |

## Artigos que mudam decisão

| Artigo | O que mostra |
|---|---|
| Yuan e outros, OSDI 2014 | 92% das falhas catastróficas vêm de tratar mal um erro já avisado |
| Inozemtseva e Holmes, ICSE 2014 | Cobertura não serve de meta de qualidade |
| Just e outros, FSE 2014 | Mutação representa bem boa parte dos defeitos reais |
| Petrović e outros, ICSE 2021 | Quem vê mutações na revisão escreve testes melhores |
| Luo e outros, FSE 2014 | De onde vêm os testes instáveis |
| Sadowski e outros, CACM 2018 | O que faz uma análise estática ser ouvida |
| Goldstein e outros, ICSE 2024 | Onde o teste de propriedade compensa |
| John Hughes, 2019 | Como escrever propriedades, e quais acham mais defeito |
| Nagappan e outros, EMSE 2008; Fucci e outros, 2016 | O que o TDD muda, e que o ritmo pesa mais que a ordem |

## Glossário curto

| Inglês | Aqui |
|---|---|
| *assertion* | conferência |
| *test double* | dublê |
| *flaky* | instável |
| *mutant, killed, survived* | mutação, pega, sobreviveu |
| *seam* | costura |
| *property-based testing* | teste de propriedade |
| *shrinking* | encolher o caso que falhou |
| *fixture* | dado ou ambiente preparado para o teste |
| *oracle* | de onde vem a resposta certa |
| *smoke test* | teste de fumaça: liga e não pega fogo |
