# 09. Onde os livros discordam, e o que se repete sem prova

Princípio é bom conselho num contexto. Quando dois se chocam, o contexto decide.

## 1. Conflitos entre princípios

| De um lado | Do outro | Como decidir |
|---|---|---|
| **DRY** | **Duplicar custa menos que a abstração errada** (Metz) | Se a regra mudar, os dois **têm** de mudar juntos? Sim: unifique. Só parecidos: espere a terceira vez |
| **YAGNI** | **Pensar no futuro** | Custo de acrescentar depois. Parecido: espere. Muito maior (formato gravado, protocolo, permissão): pense agora |
| **Funções minúsculas** (Martin) | **Módulos profundos** (Ousterhout) | Dá para entender cada pedaço sozinho? Se é preciso ler todos, junte |
| **Comentário é falha** (Martin) | **Comentário é parte do desenho** (Ousterhout) | Nome bom primeiro. O porquê e o contrato público sempre por escrito |
| **Teste primeiro** | **Desenho primeiro** | Regra clara ou bug: teste primeiro. Interface ainda incerta: esboce duas, depois teste |
| **Camadas e inversão** | **Simplicidade** | Existe troca ou teste que a interface torna possível **hoje**? Senão, chame direto |
| **Falhar cedo** | **Continuar funcionando** | Falhe cedo no desenvolvimento e na partida. Em produção, isole a falha e siga com o resto |
| **Não quebrar ninguém** | **Limpar o antigo** | Acrescenta, migra, remove, com condição escrita para a remoção |
| **Corrigir a causa** | **Conter já** | Os dois, nesta ordem no incidente: conter, depois a causa. Diga qual você fez |
| **Consistência com o projeto** | **Jeito melhor** | Siga o projeto e proponha a troca à parte, para o conjunto todo |
| **Fatia vertical** | **O incremento é a abstração, e não a função** (Ousterhout) | Entregue por fatias, e pare para desenhar a abstração quando a segunda fatia tocar o mesmo módulo |
| **Pequenos PRs** | **Mudança completa** | Fatias que funcionam sozinhas, com chave desligada se preciso |

Martin e Ousterhout debateram por escrito entre 2024 e 2025. Concordam que dividir demais é possível, que
quem lê importa mais que quem escreve e que algum comentário é necessário. Discordam na dose.

**Ordem de prioridade quando nada mais desempata:**
1. Segurança e dados das pessoas.
2. Correção: faz o que deveria.
3. Clareza: a próxima pessoa entende.
4. Facilidade de mudar.
5. Desempenho além da meta.
6. Elegância.

Se há meta de desempenho, ela faz parte da correção. Atraso num app de voz é defeito, e não luxo.

## 2. Afirmações para citar com cuidado

| O que se diz | O que se sabe |
|---|---|
| "Corrigir em produção custa 100 vezes mais" | A origem do número é duvidosa. Um estudo de 171 projetos (2006 a 2014) não achou prova do efeito. O retorno rápido continua valendo, por outros motivos: menos suspeitos e menos gente afetada |
| "Há programadores 10 vezes melhores" | Uma análise do SEI com 494 alunos de um curso (a maioria já na profissão, metade com menos de um ano), nos mesmos 10 exercícios, achou que cerca de metade da variação está **dentro** da mesma pessoa, de uma tarefa para outra, e que os extremos vêm mais de poucos resultados muito ruins. Não planeje com base nisso |
| "O cone da incerteza se estreita sozinho" | Só se alguém agir para reduzir a incerteza. O próprio Boehm disse, em 1981, que definiu as faixas de forma subjetiva, e dados publicados por Little em 2006 as contrariam |
| "TDD reduz os defeitos em 40% a 90%" | É de um estudo com quatro equipes, comparadas a projetos parecidos. Outro estudo, com 39 profissionais, ligou o ganho a passos curtos e regulares, e não à ordem de escrever o teste antes ou depois |
| "80% de cobertura é seguro" | Cobertura mostra o que falta, e não a qualidade do que há (capítulo 05) |
| "Otimização prematura é a raiz de todo mal" | Metade da frase. A outra manda não perder os 3% críticos (capítulo 04) |
| "Revisão serve para achar bugs" | Acha alguns. Na amostra da Microsoft (570 comentários), 29% eram melhorias de código e 14% defeitos, quase todos simples. Espalhar conhecimento foi um ganho relatado, e não medido (capítulo 08) |
| "Adicionar gente sempre atrasa" | O próprio Brooks apresenta a lei como simplificação exagerada. Vale mais para o fim do projeto e trabalho muito interligado |
| "Microsserviços são mais escaláveis e modernos" | Resolvem problema de equipes e de escala desigual, e cobram o preço de sistema distribuído. Assunto da skill de arquitetura |
| "Seguir SOLID garante bom desenho" | São pistas sobre dependência e mudança. Em excesso, geram camadas rasas |

## 3. Ao citar uma lei

- [ ] O contexto de origem se parece com o nosso? Mainframe de 1975, Java corporativo de 2003 e monorepo do
      Google não são um app de poucos usuários.
- [ ] É medição ou experiência de autor? As duas valem, com pesos diferentes.
- [ ] A frase completa diz o mesmo que o pedaço famoso?
- [ ] O argumento fica de pé sem o nome do autor? Se só o nome sustenta, é autoridade, e não razão.

## 4. As leis, em uma linha

| Lei | Diz | Use para |
|---|---|---|
| Brooks | Gente nova em projeto atrasado atrasa mais | Cortar escopo primeiro |
| Conway | O sistema copia a comunicação de quem o faz | Dividir trabalho nas fronteiras certas |
| Hyrum | Todo comportamento visível vira dependência | Expor o mínimo |
| Gall | O complexo que funciona nasceu simples | Começar pelo esqueleto que anda |
| Goodhart | Medida que vira meta deixa de medir | Olhar várias medidas |
| Hofstadter | Demora mais do que se espera, mesmo contando com isso | Dar faixa |
| Parkinson | O trabalho ocupa o tempo disponível | Limitar o escopo por tempo |
| Postel | Rigoroso no que envia, tolerante no que recebe | Compatibilidade. Tolerância demais esconde erro e abre brecha: documente o que aceita |
| Lehman | Sistema em uso muda sem parar e fica mais complexo, se ninguém agir | Reservar esforço para arrumar |
| Kernighan | Depurar é mais difícil que escrever; não use toda a esperteza ao escrever | Preferir o óbvio |
| Chesterton | Não derrube a cerca sem saber por que está ali | Ler a história antes de remover |
| Pareto | Poucas causas respondem pela maior parte do efeito | Medir e atacar o topo |
