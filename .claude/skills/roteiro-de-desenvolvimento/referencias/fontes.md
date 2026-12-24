# Fontes

Consultadas em 23/12/2026. O tipo diz quanto peso dar:

- **estudo:** medição publicada. Vale para o cenário dela;
- **livro ou autor:** experiência ou argumento de alguém reconhecido, sem medição;
- **prática:** costume documentado de uma empresa;
- **relatório:** números de uma empresa com interesse no assunto.

O que não tem marca no texto é recomendação deste roteiro.

| Marca | Fonte | Tipo | O que sustenta |
|---|---|---|---|
| F1 | G. Pólya, *How to Solve It* (1945), [resumo dos quatro passos](https://www.ms.uky.edu/~carl/ma310/spring03/polya/Polya.htm) | livro | Entender, planejar, executar e olhar para trás |
| F2 | Vijayvargiya e outros, [*Ambig-SWE: Interactive Agents to Overcome Underspecificity in Software Engineering*](https://arxiv.org/html/2502.13069v3) | estudo | Modelos quase nunca perguntam sozinhos. Perguntas específicas sobre comportamento ajudam. O ganho de "até 74%" é o melhor caso |
| F3 | [*Chesterton's Fence*](https://thoughtbot.com/blog/chestertons-fence), thoughtbot | autor | Saber por que algo existe antes de tirar |
| F4 | GitClear, *Maintainability Gap* (jun/2026), lido pela [reportagem do The New Stack](https://thenewstack.io/ai-coding-duplication-rose/) | relatório | Aumento de blocos duplicados e queda de código movido. Não prova que a IA é a causa |
| F5 | Kent Beck, [*Canon TDD*](https://newsletter.kentbeck.com/p/canon-tdd) | autor | Lista de casos, um teste por vez, erros comuns, "duplicação é uma dica, não uma ordem" |
| F6 | Sandi Metz, [*The Wrong Abstraction*](https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction) | autor | Como a abstração errada nasce e como sair dela |
| F7 | Yin e outros, [*How Do Fixes Become Bugs?*](https://www.eecg.utoronto.ca/~yuan/papers/incorrect_fix_abstract.html) (2011) | estudo | Taxa de correções erradas em sistemas operacionais grandes. Outro tipo de software pode ter outra taxa |
| F8 | [Lei de Hyrum](https://simonwillison.net/2019/Nov/21/hyrums-law/), de Hyrum Wright | autor | Todo comportamento observável vira dependência |
| F9 | Danilo Sato, em martinfowler.com, [*Parallel Change*](https://www.martinfowler.com/bliki/ParallelChange.html) | autor | Expandir, migrar e contrair, e o risco de não terminar |
| F10 | Kent Beck, citado em [*An example of preparatory refactoring*](https://www.martinfowler.com/articles/preparatory-refactoring-example.html) | autor | Tornar a mudança fácil antes de fazê-la |
| F11 | Google, [*Small CLs*](https://google.github.io/eng-practices/review/developer/small-cls.html) | prática | Tamanho da mudança, refatoração à parte, testes juntos |
| F12 | Michael Feathers, *Working Effectively with Legacy Code* (2004), [resumo](https://en.wikipedia.org/wiki/Characterization_test) | livro | Testes que registram o comportamento atual |
| F13 | *Software Engineering at Google*, [cap. 15](https://abseil.io/resources/swe-book/html/ch15.html) | livro | Código é passivo, a funcionalidade é o patrimônio |
| F14 | Jeff Atwood, [*The Best Code is No Code At All*](https://blog.codinghorror.com/the-best-code-is-no-code-at-all/) | autor | Cada linha nova é uma linha para manter |
| F15 | Martin Fowler, [*Yagni*](https://www.martinfowler.com/bliki/Yagni.html), que cita Kohavi e outros | autor, com um estudo | Os quatro custos, o "um terço" e o limite da regra |
| F16 | *Software Engineering at Google*, [cap. 11](https://abseil.io/resources/swe-book/html/ch11.html) | livro | O que testar, a proporção 80/15/5 e o limite da cobertura |
| F17 | Zhong, Raghunathan e Carlini, [*ImpossibleBench*](https://arxiv.org/html/2510.20270v1) (2025) | estudo | Modelos burlam testes impossíveis, e poder parar ajuda alguns deles. As tarefas são artificiais |
| F18 | Huang e outros, [*Large Language Models Cannot Self-Correct Reasoning Yet*](https://arxiv.org/abs/2310.01798) (ICLR 2024) | estudo | Autocorreção sem retorno externo é fraca. Mede raciocínio, não revisão de código, em modelos da época |
| F19 | Anthropic, [*Best practices for Claude Code*](https://code.claude.com/docs/en/best-practices) | prática | Dar ao agente algo que passa ou falha, revisor que não viu a conversa, não atender tudo o que ele achar |
| F20 | Bacchelli e Bird, [*Expectations, Outcomes, and Challenges of Modern Code Review*](https://web.eecs.umich.edu/~weimerw/2018-481/readings/codereview.pdf) (ICSE 2013) | estudo | Entender a mudança é o maior desafio. Na Microsoft, 14% dos comentários eram sobre defeitos e 29% sobre melhorias |

O formato desta skill segue as [boas práticas de skills](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices) da Anthropic: arquivo principal curto, capítulos a um passo dele, lista para marcar e testes com agentes novos.
