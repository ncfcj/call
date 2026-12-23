---
name: fundamentos-devops
description: Usar em perguntas e decisões de DevOps, como CI/CD, ciclo de vida, deploy, rollback, métricas DORA, SRE e incidentes, e ao criar ou revisar workflows, runners, actions e tags do GitHub Actions.
---

# Fundamentos de DevOps e GitHub Actions

Pesquisa de 23/12/2026. Serve para responder, decidir e revisar tudo o que leva o código do computador de quem escreve até
o usuário, e o que acontece depois que ele está no ar.

Os capítulos ficam em `referencias/`, ao lado deste arquivo. Se a pasta não estiver aqui, leia em
https://github.com/ncfcj/call/tree/main/.claude/skills/fundamentos-devops/referencias

## Como usar

1. Ache o capítulo na tabela e leia-o antes de responder. Não carregue todos.
2. Olhe o que existe de verdade: workflows, scripts de deploy, último run, último deploy.
3. Limite, preço, versão ou prazo do GitHub: confira na documentação do dia. É a parte que mais envelhece.
4. Decisão: use o modelo do capítulo [Decisões](referencias/decisoes.md).

## Qual capítulo ler

| Assunto ou sintoma | Capítulo |
|---|---|
| O que é DevOps, cultura, times, SRE, engenharia de plataforma | [Fundamentos](referencias/fundamentos.md) |
| Etapas do ciclo de vida, branches, PR, versão, ambientes, "pronto" | [Ciclo de vida](referencias/ciclo-de-vida.md) |
| CI lenta, instável ou que ninguém respeita | [Integração contínua](referencias/integracao-continua.md) |
| Deploy, release, rollback, migração de banco, feature flag, canário | [Entrega contínua](referencias/entrega-continua.md) |
| Infraestrutura como código, contêiner, GitOps, configuração, backup | [Infraestrutura](referencias/infraestrutura.md) |
| Monitorar, alertar, SLO, incidente, postmortem | [Operação](referencias/operacao.md) |
| Medir a entrega (DORA) sem se enganar | [Métricas](referencias/metricas.md) |
| Segredos, dependências, SLSA, SBOM, ataques à esteira | [Segurança](referencias/seguranca.md) |
| **Actions:** sintaxe, eventos, contextos, matriz, concorrência, cache | [Workflows](referencias/actions-workflows.md) |
| **Actions:** runners do GitHub e próprios, rótulos, custo, versão | [Runners](referencias/actions-runners.md) |
| **Actions:** usar e escrever actions, fixar versão, tags | [Actions e tags](referencias/actions-actions-e-tags.md) |
| **Actions:** permissões, PR de fora, injeção, OIDC, cache envenenado | [Segurança do Actions](referencias/actions-seguranca.md) |
| **Actions:** nuvem, registros, Apps, webhooks, bots, notificações | [Integrações](referencias/actions-integracoes.md) |
| Comparar opções, revisar um workflow, planejar uma melhoria | [Decisões](referencias/decisoes.md) |
| Como o Call entrega hoje e o que já se sabe que falta | [O caso do Call](referencias/call.md) |
| De onde vem a afirmação, o que estudar | [Bibliografia](referencias/bibliografia.md) |

Vizinhos: a plataforma GitHub (rulesets, tokens, releases, Packages, Apps, planos) fica na `fundamentos-github`; servidor e
WSL, na `fundamentos-linux`; desenho para escala, na skill de arquitetura; que teste escrever, na skill de testes.

## Regras do dia a dia

**Entregar**
1. Lote pequeno. Mudança menor é mais fácil de revisar, de testar e de desfazer.
2. Compile **uma vez** e leve o mesmo artefato por todos os ambientes. Recompilar para produção é publicar algo não testado.
3. Deploy não é release: pôr no ar e ligar para o usuário são decisões separadas.
4. Todo deploy tem um jeito de voltar, testado antes de precisar. Banco não volta: mude em etapas compatíveis.
5. Principal quebrada é a prioridade número um. Reverta primeiro, investigue depois.

**Operar**
6. Alerte sobre o que o usuário sente, não sobre CPU alta.
7. Backup só conta depois de restaurado.
8. Incidente termina com uma mudança no sistema, não com um culpado.
9. Métrica serve para a equipe melhorar. Virou meta, vira número maquiado.

**GitHub Actions**
10. `permissions: contents: read` no topo; o job que precisa de mais pede só o que falta.
11. Action de terceiros travada num commit (lockfile ou SHA de 40 caracteres). Tag pode ser movida.
12. Texto que vem de fora (título, branch, comentário, input) entra por `env:`, nunca com `${{ }}` dentro do `run:`.
13. `timeout-minutes` em todo job. O padrão é 6 horas.
14. `concurrency` separa eventos diferentes. Cancele CI velha de PR; nunca cancele um deploy no meio.
15. Runner próprio não executa código de quem você não conhece.
16. Agendamento atrasa e pode ser pulado. Não use `schedule` para nada com hora marcada.
17. Um job final único (como `ci-ok`) é o check obrigatório, e ele confere o resultado de todos os outros.

## Sintoma e primeira suspeita

| Sintoma | Primeira suspeita | Prova |
|---|---|---|
| Workflow não dispara | Evento criado com `GITHUB_TOKEN`, arquivo fora da branch padrão ou filtro de `paths` | Aba Actions; quem criou o evento |
| Run cancelado sozinho | Mesmo grupo de `concurrency` que outro evento | Comparar horários dos runs do grupo |
| Check obrigatório "pendente" para sempre | Workflow pulado por filtro de branch ou caminho | O workflow não aparece no PR |
| Job na fila sem começar | Nenhum runner com **todos** os rótulos, ou runner desatualizado | Settings > Actions > Runners |
| Segredo vazio | PR de fork ou do Dependabot | `github.actor` e origem do PR |
| `Resource not accessible by integration` | Falta uma permissão no `GITHUB_TOKEN` | Log "Set up job", lista de permissões |
| Passo falha no meio de um pipe e o job fica verde | `run` sem `shell: bash` não liga o `pipefail` | Comando antes do <code>\|</code> |
| Passa aqui, falha no CI | Versão de ferramenta, ordem dos testes, relógio ou rede | Mesmo comando em ambiente limpo |
| CI ficou lenta aos poucos | Cache que não acerta, testes em série, dependência nova | Tempo por passo; "cache hit" no log |
| Deploy verde, usuário reclama | Verificação de saúde rasa | Testar o caminho do usuário após o deploy |

## Revisão de uma mudança em workflow

- [ ] `permissions` mínimas e `timeout-minutes` em cada job?
- [ ] Actions travadas num commit, com a versão legível ao lado?
- [ ] Algum `${{ }}` com dado de fora dentro de `run:`?
- [ ] Um PR de fork consegue chegar a segredo, token de escrita, cache confiável ou runner próprio?
- [ ] O grupo de `concurrency` pode cancelar algo que não deveria?
- [ ] O que acontece se rodar duas vezes, ou parar no meio?
- [ ] O job que resume continua falhando quando um dos outros é cancelado ou pulado?
- [ ] `actionlint` e `zizmor` passam?
- [ ] O comentário diz **por que** o passo estranho existe?

## Origem das afirmações

**[oficial]** documentação ou anúncio do fornecedor; **[norma]** especificação; **[livro]** ou **[artigo]** de autor
reconhecido; **[pesquisa]** estudo com dados; **[relato]** análise de terceiros; **[medido]** visto por nós, com a data;
**[Call]** está no repositório. Sem marca, é recomendação desta skill.
