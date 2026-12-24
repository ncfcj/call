# Cheiros de código

Cheiro é uma pista que se vê rápido e que **pode** indicar um problema. Não é defeito nem ordem de mudar. Antes de agir, complete a frase: "isto vai atrapalhar quando alguém precisar ___". Sem complemento, deixe.

Os 24 nomes são da segunda edição de *Refactoring* (Fowler e Beck). [livro] A leitura em Rust e a coluna "deixe quando" são nossas. Os remédios estão em [catalogo.md](catalogo.md).

## Os que mais aparecem

| Cheiro | Como se vê em Rust | Remédio | Deixe quando |
|---|---|---|---|
| **Nome misterioso** | `data`, `handle2`, `process`, `flag` | Renomear. Se não acha nome, dividir | O escopo tem poucas linhas (`i`, `c` num fechamento curto) |
| **Código duplicado** | O mesmo `match` ou a mesma conta em dois lugares | Extrair função, mover para o tipo | A semelhança é coincidência: mudam por motivos diferentes |
| **Função longa** | Comentários separando partes; variáveis que só vivem num pedaço | Extrair função, separar fases, decompor condição | É uma sequência reta ou um `match` de despacho com braços curtos |
| **Muitos parâmetros** | Mais de 4 ou 5; vários `bool`; `None, None, true` na chamada | `struct` de parâmetros, passar o objeto inteiro, tirar a flag | Construtor interno, chamado uma vez |
| **Dado global** | `static` com `Mutex`, `OnceLock` mutável | Encapsular, passar por parâmetro | Valor fixo depois de iniciado |
| **Dado mutável** | `let mut` que muda de sentido; campo que qualquer um altera | Dividir a variável, separar consulta de mudança, calcular na hora | Laço quente com buffer reaproveitado |
| **Mudança divergente** | Um módulo muda por três motivos sem relação | Separar fases, extrair módulo | Os motivos ainda são hipótese |
| **Cirurgia de espingarda** | Uma regra nova exige editar seis arquivos | Juntar o que muda junto, mover função | O compilador aponta todos os lugares (`match` exaustivo) |

## Dados e tipos

| Cheiro | Como se vê em Rust | Remédio | Deixe quando |
|---|---|---|---|
| **Inveja de dados** | Função que só usa campos de outro tipo | Mover para o `impl` dele | A regra junta vários tipos e nenhum é dono |
| **Grupo de dados** | `host, porta, tls` sempre juntos | `struct` | Aparecem juntos uma vez só |
| **Obsessão por primitivos** | `u64` como id, `String` como estado, `f32` como decibel | Tipo novo, `enum`, `Duration` | Valor local que não sai da função |
| **Campo temporário** | `Option` que só vale durante uma operação | `enum` de estado, mover para uma `struct` da operação | |
| **Classe de dados** | `struct` só com `pub`, regras espalhadas fora | Levar as regras para o `impl` | É contrato: corpo de API, linha do banco, configuração |
| **Classe grande** | `struct` com dezenas de campos, usados em grupos | Extrair `struct` por grupo | |
| **Intimidade demais** | Dois módulos que mexem nos campos um do outro | Mover, ou criar um terceiro módulo | |

## Estrutura

| Cheiro | Como se vê em Rust | Remédio | Deixe quando |
|---|---|---|---|
| **`switch` repetido** | O mesmo `match tipo` em vários lugares, com `_ =>` escondendo casos | Método no `enum`, ou `trait` se quem estende é de fora | Um `match` exaustivo por operação: o compilador cuida |
| **Laço** | `for` que só filtra e acumula | Iterador | Há efeito, erro no meio ou saída antecipada |
| **Elemento preguiçoso** | Função ou módulo que não acrescenta nada | Trazer para dentro | O nome explica algo que o corpo não diz |
| **Generalidade especulativa** | `trait` com uma implementação, genérico com um uso, gancho sem cliente | Apagar | Existe para o teste trocar rede ou relógio |
| **Corrente de mensagens** | `a.b().c().d()` atravessando objetos | Pedir ao primeiro o que você quer | Iteradores e construtores encadeados |
| **Intermediário** | `struct` em que quase tudo só repassa | Tirar do meio | Esconde de propósito uma biblioteca (`nexus-transporte`) |
| **Interfaces diferentes para o mesmo papel** | `start`/`begin`, `Result`/`Option` para a mesma falha | Igualar assinaturas, depois `trait` se preciso | |
| **Herança recusada** | Raro em Rust: `trait` com métodos `unimplemented!()` | Dividir o `trait` | |
| **Comentário como desodorante** | Parágrafo explicando um trecho confuso | Clarear o trecho e ver se o comentário ainda faz falta | Explica o porquê |

## Outros, de fora da lista

| Cheiro | Sinal | Origem |
|---|---|---|
| **Módulo raso** | A interface é quase tão complicada quanto o que ela esconde | Ousterhout [livro] |
| **Vazamento de informação** | A mesma decisão (formato, ordem, unidade) mora em dois módulos | Ousterhout [livro] |
| **Decomposição temporal** | Módulos separados por ordem de execução ("ler", "tratar", "gravar") que conhecem o mesmo formato | Ousterhout [livro] |
| **Métodos siameses** | Não dá para entender um sem ler o outro | Ousterhout [livro] |
| **Difícil de descrever** | A documentação completa fica enorme, porque a coisa é confusa | Ousterhout [livro] |
| **Acoplamento temporal escondido** | `b()` só funciona depois de `a()`, e nada avisa. Em Rust: `b` recebe o que `a` devolve | Martin [livro] |
| **Condição negativa** | `if !nao_conectado` | Martin [livro] |
| **Limite espalhado** | `n + 1` em vários pontos, em vez de uma variável com nome | Martin [livro] |

## Até onde a evidência vai

- Seis profissionais fizeram três tarefas em quatro sistemas Java, com o tempo medido por arquivo. Descontados tamanho do arquivo e número de alterações, **nenhum dos 12 cheiros estudados aumentou o esforço**. Tamanho e quantidade de mudanças explicaram quase tudo. [estudo: Sjøberg e outros, 2013]
- **Repetição divide os estudos.** Num deles, 52% dos grupos de clones tinham diferenças, 28% delas sem querer, e cerca de metade das não intencionais era defeito. [estudo: Juergens e outros, 2009] Em quatro projetos C, 80% ou mais dos defeitos não tinham relação com clone. [estudo: Rahman e outros] As duas coisas cabem juntas: a cópia em si raramente é o defeito. **Esquecer uma cópia ao mudar a outra** é.

Conclusão prática: use o cheiro para decidir **onde olhar**, não para contar pontos. Arquivo menor e mudança menor valem mais que zerar uma lista.

## Fontes

- Capítulo dos cheiros, com um resumo de cada: https://www.informit.com/articles/article.aspx?p=2952392
- Sinais de alerta de Ousterhout: https://yingang.github.io/aposd-zh/en/summary.html
- Lista de *Clean Code*, primeira edição: https://tomdu.github.io/2019/08/11/Clean-Code-Smells-and-Heuristics
- Sjøberg e outros: https://www.simula.no/research/quantifying-effect-code-smells-maintenance-effort
- Juergens e outros: https://arxiv.org/abs/1701.05472
- Rahman, Bird e Devanbu: https://microsoft.com/en-us/research/wp-content/uploads/2016/02/rahman2010cws.pdf
