# Pull requests, checks e merge

## O fluxo que os dados defendem

Branch curta, PR pequeno, CI rápido e merge na `main` no mesmo dia. A pesquisa da DORA associa melhor
desempenho a **três branches ativas ou menos**, merge na principal **ao menos uma vez por dia** e nada de
congelamento de código. [estudo: [DORA, trunk-based development](https://dora.dev/capabilities/trunk-based-development/)]

GitFlow (com `develop` e branches de release longas) só se paga quando é preciso manter várias versões
vivas ao mesmo tempo. Um app com atualização automática e um servidor só não precisam disso.

## O que o GitHub testa num PR

Num evento `pull_request`, o workflow roda sobre um **commit de merge de teste** (a `main` de agora com o
PR aplicado), não sobre o último commit da branch. Por isso:

- `github.sha` não é o commit que aparece no PR. Para nomear um artefato, use
  `github.event.pull_request.head.sha`.
- Com conflito, não existe commit de merge, e o workflow não roda.
- Verde ontem não garante verde hoje: a `main` andou.

## Check e status: duas coisas parecidas

| | Check | Commit status |
|---|---|---|
| Quem cria | Só GitHub Apps, como o Actions | Qualquer um com permissão de escrita |
| O que traz | Saída, anotações nas linhas, repetir | Um estado, um link e uma descrição |
| API | `/commits/{sha}/check-runs` | `/commits/{sha}/statuses` |

Consultar só uma das duas dá a impressão errada de que "não há CI".
[oficial: [Status checks](https://docs.github.com/en/pull-requests/reference/status-checks)]

## Check obrigatório: as armadilhas

`success`, `skipped` e `neutral` contam como aprovado. Disso saem os três erros clássicos:

| Situação | Resultado | Correção |
|---|---|---|
| **Workflow** inteiro pulado por `paths`, `branches` ou `[skip ci]` | O check fica "Pending" para sempre e **trava** o merge | Não filtre o gatilho de um workflow obrigatório; filtre dentro do job |
| **Job** pulado por `if:` | Conta como sucesso | Certo quando é de propósito |
| Job pulado porque o `needs` dele **falhou** | Pode **liberar** o merge | Um job final com `if: always()` que confere cada resultado |
| Rodada por `workflow_dispatch` | Não conta para o PR | Use `pull_request` |

[oficial: [Troubleshooting required status checks](https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/troubleshooting-required-status-checks)]

O padrão certo é **um único check obrigatório** que resume os outros. Assim, criar ou renomear um job não
mexe nas regras do repositório:

```yaml
  ci-ok:
    if: always()
    needs: [lint, test]
    runs-on: ubuntu-latest
    steps:
      - name: Todos passaram
        env:
          RESULTADOS: ${{ join(needs.*.result, ' ') }}
        run: |
          echo "$RESULTADOS"
          for r in $RESULTADOS; do [[ $r == success ]] || exit 1; done
```

Ao tornar um check obrigatório, amarre-o ao app que o cria (GitHub Actions). Senão, qualquer integração
com permissão de escrita pode publicar um "verde" com o mesmo nome.

**Estrito ou solto.** No modo estrito ("branch atualizada antes do merge"), cada merge obriga os outros
PRs a rodar o CI de novo. No solto, dois PRs verdes podem quebrar a `main` juntos. Com poucos PRs, o
solto mais o CI da `main` basta. Com muitos, o caminho é a fila de merge.

## Os três jeitos de fazer merge

| Método | Histórico | Use quando |
|---|---|---|
| **Squash** | Um commit por PR | Padrão recomendado: cada commit da `main` é um PR, fácil de reverter e de achar |
| **Merge commit** | Guarda tudo, com o ponto de junção | A branch continua viva, ou os commits contam uma história que vale guardar |
| **Rebase** | Linear, commit a commit | Commits já limpos. Perde a assinatura verificada e muda os hashes |

Squash e branch de vida longa não combinam: os commits antigos reaparecem no próximo PR e viram conflito.
Depois de um squash, recomece a branch a partir da `main`.
[oficial: [Pull request merges](https://docs.github.com/en/pull-requests/reference/pull-request-merges)]

Deixe ligado **só** o método que vocês usam, e escolha o título do PR como mensagem do squash. O título do
PR vira linha das notas da release: escreva para quem lê a release.

## Merge automático, fila e PRs empilhados

- **Auto-merge**: junta o PR sozinho quando tudo o que é obrigatório passa. Existe em repositório público
  no Free e em privado do Pro para cima. Desliga se alguém sem permissão de escrita der push ou se a
  branch base mudar. [oficial: [Auto-merge](https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/automatically-merging-a-pull-request)]
- **Fila de merge**: testa cada PR já somado aos que estão na frente. Só existe em repositório de
  **organização**, não de conta pessoal. O workflow precisa ouvir `merge_group`, ou o check nunca chega.
  [oficial: [Merge queue](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue)]
- **PRs empilhados** (`gh stack`): dividem uma mudança grande em PRs que dependem um do outro. Regras e
  checks valem contra a base da pilha. Todos precisam estar no mesmo repositório.
  [oficial: [Stacked PRs](https://docs.github.com/en/pull-requests/reference/stacked-pull-requests)]
- **Apagar a branch depois do merge**: ligue em Settings > General > Pull Requests. Branch velha
  confunde e esconde trabalho que não entrou.

## Revisão e CODEOWNERS

O `CODEOWNERS` diz quem revisa cada caminho. **A última linha que casa vence**, não a mais específica.
Fica em `.github/`, na raiz ou em `docs/`, e vale o da **branch base**. Aprovação de um dono basta.
[oficial: [Code owners](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners)]

```text
# O geral primeiro, o sensível por último
*                    @dono
/.github/            @dono
/.github/CODEOWNERS  @dono
```

Quem trabalha sozinho não consegue aprovar o próprio PR. Exigir **0 aprovações** mantém o ganho que
importa: nada entra na `main` sem PR e sem CI verde.

## Ligar o PR à issue

`Closes #10`, `Fixes #10` ou `Resolves #10` na descrição fecham a issue no merge, **só se o PR apontar para
a branch padrão**. Para várias, repita a palavra: `Closes #10, closes #11`.
[oficial: [Linking a PR to an issue](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/linking-a-pull-request-to-an-issue)]

## Um PR fácil de revisar

- [ ] Uma mudança só, com o porquê na descrição.
- [ ] Título que serve de linha nas notas da release.
- [ ] O que foi testado, e o que não foi.
- [ ] Como desfazer, se mexe em banco, deploy ou formato de dados.
- [ ] Nenhum segredo, IP ou dado pessoal: PR, comentário e log de repositório público são públicos.
