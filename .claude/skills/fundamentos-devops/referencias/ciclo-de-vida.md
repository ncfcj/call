# Ciclo de vida do desenvolvimento

O ciclo (*SDLC*) é o caminho de uma ideia até virar software no ar, ser usada, corrigida e um dia aposentada. Em DevOps ele é
um laço: o que se aprende na operação alimenta o próximo planejamento.

## As etapas e o que cada uma precisa entregar

| Etapa | Pergunta | Saída mínima | Erro comum |
|---|---|---|---|
| Descobrir | Que problema, de quem? | Problema e critério de sucesso escritos | Começar pela solução |
| Planejar | Qual o menor passo que ajuda? | Fatia pequena, riscos, o que fica de fora | Lote de semanas |
| Desenhar | O que é difícil de desfazer? | ADR só para isso | Desenhar tudo antes |
| Construir | Funciona e dá para mudar? | Código e testes no mesmo PR | Teste "depois" |
| Verificar | O que pode quebrar? | CI verde, revisão | Só o caminho feliz |
| Entregar | Dá para voltar? | Artefato, novidades, plano de volta | Passo manual não escrito |
| Operar | O usuário está bem? | Sinal de saúde, alerta, log | Descobrir pelo usuário |
| Aprender | O que mudou no sistema? | Ação com dono | Postmortem sem ação |
| Aposentar | Quem ainda usa? | Aviso, prazo, remoção | Código morto para sempre |

O roteiro passo a passo para uma tarefa fica na skill do roteiro de desenvolvimento. Aqui estão os fundamentos.

**Modelos.** Cascata faz as etapas uma vez, em ordem: serve quando o requisito é fixo e errar custa muito. Iterativo repete em
ciclos. Scrum organiza em períodos fixos; Kanban limita o trabalho em andamento e puxa o próximo quando há vaga. Para
uma pessoa ou time pequeno, Kanban costuma bastar.

**Lei de Little:** tempo médio de entrega = itens em andamento ÷ itens concluídos por dia. Com 10 PRs abertos e 2
concluídos por dia, cada um leva 5 dias em média. Abrir o 11º não acelera nada; concluir um, sim.

## Branches

| Modelo | Como é | Use quando | Preço |
|---|---|---|---|
| Trunk-based | Branch de horas, principal sempre publicável | Um só produto no ar, testes bons | Exige esconder trabalho incompleto |
| GitHub Flow | Branch curta, PR, merge, deploy | Padrão para a maioria | Vira ruim se o PR vive semanas |
| Git Flow | `develop`, `release/*`, `hotfix/*` | Várias versões suportadas ao mesmo tempo | Merges, demora, correção em dois lugares |
| Branch de release | Corta da principal e recebe só correções | Versão instalada que precisa de conserto | Corrija na principal primeiro, depois copie (*cherry-pick*) |

Trabalho grande entra em partes sem aparecer: feature flag, interface ligada por último, *branch by abstraction* (as duas
versões atrás de uma interface) ou mudança paralela.

**Merge:** *squash* deixa um commit por PR, e reverter fica simples. *Merge commit* preserva os passos. *Rebase* deixa a
história reta. O importante é um só padrão e a principal sempre verde. **Fila de merge** (*merge queue*) testa o PR já somado
aos anteriores: resolve o caso de dois PRs verdes que juntos quebram. Exige `merge_group` no workflow.

## Revisão

- PR pequeno, com um assunto. Refatoração e mudança de comportamento em PRs separados.
- A descrição diz por quê, como foi testado, risco e como voltar.
- Máquina cuida de formato e estilo; gente cuida de intenção, desenho, erro e segurança.
- Revisão parada é fila. Revisar vem antes de começar outra coisa.

## Versão e novidades

**SemVer** `MAIOR.MENOR.CORREÇÃO`: quebra compatibilidade, soma sem quebrar, corrige. Antes da 1.0.0, tudo pode mudar. [norma]
Para biblioteca e API, siga à risca. Em aplicativo com atualização automática, a versão identifica o que está instalado;
CalVer (`2026.12`) também serve.

- Versão publicada nunca muda de conteúdo. Errou, publique outra.
- Guarde a versão num só lugar e confira a tag contra ela na esteira.
- Changelog é para gente: o que mudou para quem usa. Lista de commits é para quem desenvolve.
- *Conventional Commits* (`feat:`, `fix:`) permitem gerar versão e changelog sozinhos. Só ajudam se todos seguem.

## Ambientes

| Ambiente | Para quê | Cuidado |
|---|---|---|
| Local | Retorno em segundos | Mesmas versões do CI |
| CI | Prova em máquina limpa | Descartável, sem estado |
| Prévia por PR | Ver a mudança | Nunca com dados reais |
| Homologação | Ensaiar o deploy | Se difere da produção, mente |
| Produção | A verdade | Observável e reversível |

Reduza três distâncias entre desenvolvimento e produção: tempo, pessoas e ferramentas ([12factor.net](https://12factor.net/dev-prod-parity)).
Poucos ambientes iguais valem mais que muitos diferentes.

## Pronto quer dizer

- [ ] Faz o que foi pedido, e o critério de sucesso foi conferido
- [ ] Testes novos cobrem o comportamento e o erro; os antigos passam
- [ ] Dá para ver no ar se funciona (log, métrica ou checagem)
- [ ] Dá para voltar, ou está escrito por que não dá
- [ ] Documentação e novidades atualizadas
- [ ] A flag ou o código temporário tem data para sair

## Dependências e dívida

- Atualize sempre um pouco. Salto de dois anos é um projeto.
- Espere alguns dias antes de adotar versão recém-publicada: pacote malicioso costuma ser descoberto cedo. O Dependabot
  espera 3 dias por padrão desde julho de 2026, exceto correção de segurança. [oficial]
- Lockfile sempre no git em aplicativo.
- Dívida técnica vai para a backlog com o custo de não pagar. "Refatorar X" não compete com nada; "cada mudança em X leva o
  dobro" compete.

Fontes deste capítulo: [bibliografia](bibliografia.md#integração-entrega-e-ciclo-de-vida).
