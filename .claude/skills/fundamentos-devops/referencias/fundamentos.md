# O que é DevOps

DevOps é um jeito de trabalhar em que quem escreve o software também responde por ele funcionando, com automação e
retorno rápido para que mudar seja barato e seguro. Não é um cargo, uma ferramenta nem um time no meio dos outros dois.

O problema de origem: desenvolvimento era cobrado por mudar, operação por não cair. Com metas opostas, cada lado se
protegia, as entregas ficavam raras e grandes, e por isso mesmo mais perigosas. O nome vem dos DevOpsDays de 2009.

## Os modelos que organizam a ideia

**As Três Maneiras** (Gene Kim) [livro]

| Maneira | Pergunta | Prática |
|---|---|---|
| Fluxo | Quanto tempo uma ideia leva até o usuário? | Lote pequeno, limite de trabalho em andamento, esteira automática |
| Retorno | Em quanto tempo sabemos que quebrou? | Testes rápidos, telemetria, quem fez acompanha no ar |
| Aprendizado contínuo | O mesmo erro volta? | Postmortem sem culpa, experimentos, tempo para melhorar o processo |

Otimize o sistema inteiro. Acelerar uma etapa que não é o gargalo só aumenta a fila na etapa seguinte.

**CALMS**: Cultura, Automação, Lean, Medição e Compartilhamento (*Sharing*). Serve como diagnóstico: qual das cinco está
mais fraca? Comprar ferramenta melhora só a segunda.

**Cultura segundo Westrum** [pesquisa]: na cultura de poder, a má notícia é escondida; na burocrática, é ignorada fora do
regulamento; na generativa, é investigada. O DORA relaciona a cultura generativa a melhor entrega. Teste prático: o que
acontece com quem avisa que errou?

## DevOps, SRE e engenharia de plataforma

| | Pergunta que responde | Entrega típica |
|---|---|---|
| DevOps | Como desenvolver e operar juntos? | Princípios e práticas |
| SRE | Quanta falha é aceitável, e o que fazemos quando passa? | SLO, orçamento de erro, plantão, menos trabalho manual |
| Plataforma | Como dar isso pronto para vários times? | Esteira, ambientes e modelos de autosserviço |

O Google resume SRE como uma implementação concreta de DevOps, e limita o trabalho manual repetitivo (*toil*) a 50% do tempo
de quem opera. [livro]

Plataforma só se paga com vários times repetindo o mesmo trabalho. Com uma pessoa, "plataforma" é um script bem
escrito e um guia.

## Times

*Team Topologies* descreve quatro tipos: alinhado ao fluxo (dono de uma parte do negócio de ponta a ponta), plataforma,
capacitador e de subsistema complicado. Eles se relacionam por colaboração, serviço ou facilitação. A ideia central é
**carga cognitiva**: um time só cuida bem do que cabe na cabeça dele. [livro]

A **Lei de Conway** diz que o sistema copia a comunicação de quem o faz. Vale também para uma pessoa com agentes: divida
o trabalho por fronteiras que já existem no código, senão os PRs brigam entre si.

## O que a pesquisa mostra

O DORA estuda entrega de software desde 2014. Os pontos mais úteis: [pesquisa]

- **Velocidade e estabilidade andam juntas.** Quem entrega mais vezes, em lotes menores, tende a falhar menos.
- **Aprovação externa pesada não reduziu falha** nos dados deles, e atrasa. Revisão entre pares e testes automáticos
  funcionam melhor.
- **Trunk-based** está associado a melhor desempenho: três ou menos branches ativas, integração ao menos diária, sem
  congelamento.
- **IA amplifica o que existe.** O relatório de 2025 (cerca de 5 mil respostas) associou o uso de IA a mais entrega **e** a
  mais instabilidade. Testes fortes, lote pequeno e retorno rápido são o que protege.

Correlação não é causa, e os dados vêm de questionário. Use como hipótese a testar no seu caso.

## Equipe de uma pessoa

O que muda quando não há com quem dividir:

- **Vale muito:** automação de teste e deploy, voltar em um comando, backup testado, alerta que chega no celular, guia do que
  fazer. Tudo isso substitui a memória de alguém que não está lá.
- **Vale pouco:** aprovação formal de si mesmo, vários ambientes permanentes, Kubernetes, painel que ninguém abre.
- **Troque o segundo par de olhos** por revisão automática, um agente revisor e um intervalo entre escrever e aprovar.
- **Fator ônibus = 1.** O que só está na sua cabeça precisa estar escrito: segredos (onde estão, não o valor), domínio,
  restauração, contas.

## Mitos

| Mito | Realidade |
|---|---|
| "Contratamos um DevOps" | Criou-se um terceiro silo |
| "Temos CI/CD, temos um servidor de CI" | CI é integrar todo dia numa principal que funciona |
| "Automatize tudo" | Automatize o que se repete, dói ou é arriscado. O resto é código para manter |
| "Deploy na sexta é proibido" | Se dá medo, melhore a volta. A regra trata o sintoma |
| "Zero falhas" | 100% é a meta errada: custa caro e o usuário não percebe a diferença |

Fontes deste capítulo: [bibliografia](bibliografia.md#cultura-e-pesquisa).
