---
name: fundamentos-github
description: Consultar em qualquer dúvida ou decisão sobre GitHub, seja repositório, PR, regras, tokens, segredos, ambientes, deploy, release, tag, ghcr, Dependabot, segurança, API ou planos.
---

# Fundamentos do GitHub

Base técnica para responder perguntas e decidir sobre a plataforma, no Call, no Nexus ou em qualquer
projeto. Pesquisa de 23/12/2026. Este arquivo tem o essencial; a teoria, os exemplos e as fontes ficam em
`referencias/`.

Se a pasta `referencias/` não estiver ao lado deste arquivo, leia os capítulos em
`https://raw.githubusercontent.com/ncfcj/call/main/.claude/skills/fundamentos-github/referencias/<arquivo>`.

## Qual capítulo abrir

| A pergunta é sobre | Capítulo |
|---|---|
| Commit, branch, tag, fork, público ou privado, renomear, licença, segredo no histórico | [01-git-e-repositorio.md](referencias/01-git-e-repositorio.md) |
| Fluxo de PR, check obrigatório, squash ou merge, auto-merge, fila, CODEOWNERS | [02-pull-requests-e-merge.md](referencias/02-pull-requests-e-merge.md) |
| Papéis, ruleset, proteção de branch e de tag, políticas do Actions | [03-permissoes-e-regras.md](referencias/03-permissoes-e-regras.md) |
| `GITHUB_TOKEN`, PAT, deploy key, segredos, Dependabot sem segredo | [04-tokens-e-segredos.md](referencias/04-tokens-e-segredos.md) |
| Ambientes, aprovação, deployments, servidor que puxa, voltar versão | [05-ambientes-e-deployments.md](referencias/05-ambientes-e-deployments.md) |
| Release, tag, versão, "latest", imutabilidade, notas, atualizador | [06-releases-e-tags.md](referencias/06-releases-e-tags.md) |
| Imagem no ghcr, permissão de pacote, etiqueta ou digest, limpeza | [07-packages.md](referencias/07-packages.md) |
| Lockfile de actions, Dependabot, CodeQL, atestado, incidente | [08-seguranca.md](referencias/08-seguranca.md) |
| REST, GraphQL, limites de uso, webhook, GitHub App | [09-api-webhooks-e-apps.md](referencias/09-api-webhooks-e-apps.md) |
| O que cada plano tem, preço, minutos, limites, GitHub fora do ar | [10-planos-e-limites.md](referencias/10-planos-e-limites.md) |
| "Qual escolher?", "por que falhou?", consultas prontas, conferência | [11-decisoes-e-diagnostico.md](referencias/11-decisoes-e-diagnostico.md) |
| Como o Call e o Nexus usam o GitHub, e as armadilhas daqui | [12-github-no-call.md](referencias/12-github-no-call.md) |
| De onde veio cada coisa, livros, o que as fontes discordam | [fontes.md](referencias/fontes.md) |

**Escrever o workflow em si** (sintaxe, matriz, cache, runners, criar uma action, OIDC, injeção) fica na skill
`fundamentos-devops`, a começar por `referencias/actions-workflows.md`. O servidor fica na
`fundamentos-linux`.

**Origem de cada afirmação:** **[oficial]** documentação · **[changelog]** anúncio do GitHub, com data ·
**[incidente]** aviso oficial de ataque · **[estudo]** · **[norma]** · **[livro]** · **[medido]** testado por nós. O que não
tem marca é recomendação desta skill.

## As quinze ideias que evitam quase todo erro

1. **SHA é identidade, nome é indicação.** Deploy, imagem e action de terceiros se guardam pelo SHA ou digest.
2. **Versão publicada não muda.** Errou, lança outra. Regra de tag e release imutável fazem isso valer.
3. **O que o `GITHUB_TOKEN` faz não dispara outro workflow**, exceto `workflow_dispatch` e
   `repository_dispatch`.
4. **Declarou uma permissão, as outras viram `none`.** Leitura no topo, escrita só no job que precisa.
5. **Check pulado conta como verde; workflow pulado trava o PR.** Exija um só check, que resume os outros com
   `if: always()`.
6. **A release "latest" é uma por repositório.** Com dois produtos, declare `--latest` ou `--latest=false`.
7. **Release não é deployment.** Uma entrega a quem usa; a outra registra o que roda num lugar.
8. **O GitHub não entra no seu servidor.** Servidor em casa puxa, sem porta aberta e sem chave no GitHub.
9. **Citar `environment:` num job cria um deployment** e, se o nome não existe, cria o ambiente sem proteção.
10. **Quem tem escrita alcança os segredos do repositório.** Chave de publicação mora em ambiente restrito.
11. **PR de fork e do Dependabot não recebem segredos.** O Dependabot tem uma lista própria.
12. **Action de terceiro roda com os seus segredos.** Trave com `actions.lock` ou SHA, e use poucas.
13. **Runner próprio não atende PR de repositório público.**
14. **Segredo que chegou ao GitHub vazou.** Troque primeiro, limpe depois.
15. **Muita coisa só é grátis em repositório público.** Tornar privado desliga regras e ambientes no Free.

## Novo em 2026: a memória do modelo pode estar velha

- **`actions.lock`** trava as actions e as dependências delas, em todos os planos. ([08](referencias/08-seguranca.md))
- **`pull_request_target` bloqueado por padrão** em repositório público desde 02/12. ([03](referencias/03-permissoes-e-regras.md))
- **Políticas do Actions**: quem e qual evento podem iniciar cada workflow. ([03](referencias/03-permissoes-e-regras.md))
- **API `2026-03-10`**: PR sem `merge_commit_sha`, entre outras. ([09](referencias/09-api-webhooks-e-apps.md))
- **Cobrança do runner próprio adiada**, sem data. ([10](referencias/10-planos-e-limites.md))

## Antes de criar ou mudar um workflow de release ou deploy

- [ ] O que dispara, e quem pode disparar?
- [ ] Ele age sobre um SHA conferido, na `main` e com o CI verde?
- [ ] Qual a menor permissão de cada job? O que compila enxerga algum segredo?
- [ ] Duas execuções ao mesmo tempo fazem estrago? Falta `concurrency`?
- [ ] Se falhar no meio, o que fica para trás? Dá para rodar de novo?
- [ ] Como se confere que deu certo, e como se volta atrás?
- [ ] Mexe na "latest"? Troca arquivo de release publicada?

## Como responder

1. Comece pela recomendação, numa frase.
2. Diga o mecanismo e o custo: permissão, plano, dinheiro ou trabalho.
3. **Olhe o estado real** antes de afirmar como o repositório está: leia os workflows e consulte a API.
4. Limite, preço, plano ou recurso novo: confira na página oficial e dê a data.
5. Mudança em regra, segredo, visibilidade, tag ou release publicada só com a aprovação do dono, com o jeito de
   desfazer na mesma mensagem.
