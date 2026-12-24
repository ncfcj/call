# Fontes e leituras

Os livros foram consultados por sumários, capítulos abertos, artigos dos próprios autores e resumos publicados, e não pelo texto integral. Nada aqui é trecho copiado. Os estudos foram lidos no resumo ou no texto aberto, em 23/12/2026.

## Livros

| Livro | Bom para | Leia sabendo que |
|---|---|---|
| **Refactoring**, 2ª ed., Martin Fowler com Kent Beck, 2018 | O vocabulário e o passo pequeno. Comece por aqui | Exemplos em JavaScript. As de herança quase não se aplicam a Rust |
| **Clean Code**, 1ª ed. 2008, 2ª ed. outubro de 2025, Robert C. Martin | Nomes, funções, testes limpos. A segunda edição traz capítulo sobre IA e um apêndice com o debate sobre o livro | É o mais contestado: tamanho de função e aversão a comentário. Leia junto com Ousterhout |
| **A Philosophy of Software Design**, 2ª ed., John Ousterhout, 2021 | Módulos fundos, esconder informação, comentários | Pouco sobre testes. O autor reconheceu, no debate, ter descrito mal o TDD |
| **Tidy First?**, Kent Beck, 2023 | Arrumações pequenas e quando fazê-las | Curto, e é o primeiro de uma série |
| **Working Effectively with Legacy Code**, Michael Feathers, 2004 | Pôr teste em código que não tem | Exemplos em Java e C++. As costuras em Rust são outras |
| **The Mikado Method**, Ola Ellnestam e Daniel Brolund, 2014 | Mudança grande com muitas dependências | |
| **Software Engineering at Google**, 2020, aberto na internet | Revisão, mudanças em massa, lei de Hyrum | Escala do Google. Pegue a ideia, não o processo |
| **Your Code as a Crime Scene**, 2ª ed., Adam Tornhill, 2024 | Usar o git para achar onde a dívida dói | O autor vende a ferramenta |
| **Code Complete**, 2ª ed., Steve McConnell, 2004 | Referência ampla de construção de código | Antigo em ferramentas, atual em fundamentos |

## Onde os autores discordam

| Tema | Um lado | Outro lado | O que esta skill adota |
|---|---|---|---|
| Tamanho de função | Martin: bem pequena | Ousterhout: funda | Extrair só quando dispensa ler o corpo |
| Comentário | Martin: mal necessário | Ousterhout: a falta sai mais cara | Porquê, unidade, contrato e surpresa, sempre |
| Teste primeiro | Martin: sim, em ciclos curtos | Ousterhout: tira o foco do desenho | Teste junto com a mudança. A ordem é livre, menos em defeito: aí o teste vem antes |
| Repetição | "Não se repita" | Metz: repetição é mais barata que abstração errada | Não repetir conhecimento. Tolerar semelhança |
| Desempenho | Fowler: primeiro claro, depois ajustar com medição | Muratori: a forma "limpa" já nasce lenta | Claro no geral. No caminho quente, dados e medição mandam |

## Força da evidência

- **Boa:** mudança pequena é revista melhor; palavra inteira ajuda a entender; tamanho pesa.
- **Média:** revisão com contexto novo; relação entre complexidade cognitiva e tempo de leitura; refatoração arriscada quando mexe na estrutura.
- **Fraca ou dividida:** contagem de cheiros prever defeito; repetição ser sempre ruim; um número certo de linhas.
- **Opinião de gente experiente:** quase tudo sobre comentários, abstração e estética. É útil, e não é prova.

## Textos abertos

- Catálogo de refatorações: https://refactoring.com/catalog/
- Guia de revisão do Google: https://google.github.io/eng-practices/review/
- *Software Engineering at Google*: https://abseil.io/resources/swe-book/html/toc.html
- Debate de Ousterhout e Martin: https://github.com/johnousterhout/aposd-vs-clean-code
- *Clean Code*, 2ª edição, sumário: https://www.oreilly.com/library/view/clean-code-a/9780135398586/
- Por que as pessoas refatoram, com 44 motivos levantados: https://arxiv.org/abs/1607.02459
- Diretrizes de API do Rust: https://rust-lang.github.io/api-guidelines/

As fontes de cada afirmação estão no fim do capítulo correspondente.
