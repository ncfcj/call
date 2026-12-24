# Clareza: nomes, funções, comentários e abstrações

Código é lido muito mais vezes do que é escrito. Na dúvida, facilite a vida de quem lê.

## Nomes

- **Diga o que é, na língua do assunto.** `prazo_do_convite`, e não `data2`. No Call e no Nexus valem os termos já usados no módulo e nos documentos.
- **Palavra inteira.** Com 72 programadores profissionais de C#, palavras renderam cerca de 19% mais defeitos achados por minuto do que letras e abreviações. [estudo: Hofmeister e outros, 2017] Abreviação consagrada (`id`, `url`, `fps`) pode.
- **Tamanho conforme o alcance.** `i` num laço de três linhas. Nome completo no que atravessa módulos.
- **Unidade no nome**, quando o tipo não diz: `atraso_ms`, `taxa_kbps`.
- **Efeito no nome.** Se cria, grava ou envia, o verbo diz. `sala()` não pode criar a sala.
- **Afirmativo.** `ligado`, e não `nao_desligado`.
- **Mesma coisa, mesmo nome. Coisa diferente, nome diferente.**
- Palavras vazias (`dados`, `info`, `manager`, `util`, `processa`) costumam esconder que falta decidir o que aquilo é.

Não achou um nome bom? Escreva a frase do que ela faz. Se precisa de "e", divida. Se não consegue escrever, o desenho ainda não está claro.

## Funções

**Qual o tamanho certo?** Os autores discordam:

| Quem | Posição |
|---|---|
| Robert Martin, *Clean Code* | Bem pequenas, com uma coisa só cada. No debate de 2024 e 2025, reconheceu que a primeira edição orientava pouco sobre quando a divisão passa do ponto |
| John Ousterhout, *A Philosophy of Software Design* | Importa a **profundidade**: muito trabalho atrás de uma interface simples. Dividir demais cria funções rasas e siamesas |
| Casey Muratori | Muitas funções pequenas e polimorfismo custam caro em laço quente. No exemplo dele, a tabela foi mais de 10 vezes mais rápida que a versão com classes [artigo, medição do autor] |
| Dados: 785 mil métodos Java | Até 24 linhas, sem contar vazias e comentários, associou-se a menos mudança e menos defeito. É correlação, e varia muito entre projetos [estudo: Chowdhury e outros, 2022] |

O que os dois primeiros têm em comum, e que esta skill adota:

- **Extraia** quando quem lê a chamada **não precisa** abrir a função.
- **Não extraia** quando para entender uma é preciso ler a outra. Junte de novo.
- Uma função fica num nível só: ou conta os passos, ou faz um deles.
- Passou de umas 25 linhas? É hora de olhar, não de cortar. Sequência reta e `match` de despacho podem ser longos.
- Em laço que roda por quadro, amostra ou pacote, meça antes de escolher pela beleza.

## Fluxo

- Casos especiais saem cedo. O caminho principal fica à esquerda.
- Dê nome à condição composta: `let pode_falar = membro && !mudo && !de_castigo;`.
- Declare a variável perto do uso, já com o valor.
- Junte o que se lê junto, com uma linha em branco entre assuntos.
- Aninhamento cansa mais que comprimento. É a ideia da **complexidade cognitiva**: cada quebra do fluxo soma um, e mais um por nível em que está. Um `match` inteiro soma um só.

## Repetir ou abstrair

A repetição que faz mal é a de **conhecimento**: a mesma regra em dois lugares que precisam concordar. Linhas parecidas por acaso não são isso.

| Situação | Faça |
|---|---|
| A mesma regra de negócio, limite ou formato em dois lugares | Junte já, mesmo com duas cópias |
| Mudaram uma cópia e esqueceram a outra | Junte já |
| Trechos parecidos que mudam por motivos diferentes | Deixe |
| Segunda vez que escreve algo parecido | Aguente, e anote |
| Terceira vez | Agora dá para ver o que é comum: extraia |
| Preparação de teste | Prefira repetição que conta a história a ajudante esperto |

**Abstração errada** tem cara conhecida: extraíram cedo, veio um caso quase igual, entrou um parâmetro, depois um `if`, e ninguém mais entende. O remédio é voltar: traga o código para cada cliente, apague de cada um o que não usa, e só então procure o que restou em comum. [artigo: Sandi Metz]

Antes de criar uma camada, três perguntas:

1. O que ela **esconde**? Se nada, ela só atrapalha.
2. Quantos usos tem **hoje**?
3. Se eu precisar dela em seis meses, quanto custa criar então? Quase sempre, pouco.

## Comentários

Outro desacordo de verdade. Martin vê o comentário como um mal necessário, que envelhece mal. Ousterhout diz que a falta dele custa muito mais, porque o código não conta a intenção nem as condições. Os dois aceitam comentário que acrescenta precisão.

**Escreva:**
- o porquê, e a alternativa que não serviu;
- o que o tipo não diz: unidade, faixa, quem fecha, em que thread;
- o que surpreende, com o link do defeito ou da documentação;
- o contrato da função pública: o que promete, quando falha.

**Não escreva:**
- o que a linha já diz;
- história ("antes era assim", "agora usa X"): isso é do commit. Só fica se explicar por que o jeito óbvio **não serve**;
- código comentado;
- `TODO` sem dizer o que falta e o que o destrava.

**Mantenha verdadeiro.** Em oito projetos Apache, mudança que deixou comentário e código em desacordo teve cerca de 1,5 vez mais chance de introduzir defeito na semana seguinte. [estudo: 2024, é associação, não causa] Comentário errado é pior que nenhum: a cada mudança, leia o de cima.

Bons modelos no Call [nosso]:
- `server/src/retention.rs`, `INTERVAL`: diz por que são 6 h e não 1 h.
- `server/src/main.rs`, sobre `ADMIN_LOGIN`: diz o ataque que a conferência evita.

## Módulos

- **Fundo é melhor que raso.** Interface pequena, trabalho grande atrás.
- **Uma decisão mora num lugar.** Se o formato do pacote muda, um arquivo muda.
- **Puxe a complicação para dentro.** É melhor o módulo sofrer uma vez do que cada cliente sofrer sempre.
- **Faça o erro deixar de existir**, quando der. Apagar algo que não está lá pode ser sucesso.
- Separe o geral do específico: a regra de um cliente não entra na peça comum.
- Compare dois desenhos antes de escolher, mesmo que o primeiro pareça bom.

Para limites entre sistemas e camadas, use as skills de engenharia e de arquitetura de software.

## Consistência

Código igual ao da vizinhança se lê mais rápido, e a diferença passa a significar algo. Discorda do padrão? Mude-o em todo lugar, em outro PR, ou siga-o.

## Fontes

- Nomes: https://www.se.cs.uni-saarland.de/publications/docs/HoSeHo17.pdf
- Tamanho de método: https://arxiv.org/abs/2205.01842
- Debate de Ousterhout e Martin: https://github.com/johnousterhout/aposd-vs-clean-code
- Princípios de Ousterhout: https://yingang.github.io/aposd-zh/en/summary.html
- Muratori: https://www.computerenhance.com/p/clean-code-horrible-performance
- Quatro regras de Kent Beck: https://www.martinfowler.com/bliki/BeckDesignRules.html
- Abstração errada: https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction
- Complexidade cognitiva: https://www.sonarsource.com/blog/cognitive-complexity-because-testability-understandability/
- Comentário e código em desacordo: https://arxiv.org/abs/2409.10781
