# Permissões, rulesets e políticas do Actions

São três camadas diferentes. Um pedido precisa passar por todas:

1. **Papel**: o que a pessoa ou o token pode fazer no repositório.
2. **Regra de branch ou tag** (ruleset ou proteção de branch): o que é aceito numa referência, mesmo de
   quem tem permissão.
3. **Política do Actions**: quem e qual evento podem iniciar um workflow, e quais actions rodam.

## Papéis

**Repositório de conta pessoal** tem só dois níveis: dono e colaborador. Todo colaborador tem **escrita**.
Não existe colaborador só de leitura num repositório privado pessoal. Um colaborador já consegue publicar
releases e enviar tags. [oficial: [Personal repository permissions](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/repository-access-and-collaboration/permission-levels-for-a-personal-account-repository)]

**Repositório de organização** tem papéis graduados: Read, Triage, Moderate, Write, Maintain e Admin.
Criar release pede Write; mudar regra, segredo ou visibilidade pede Admin.
[oficial: [Repository roles](https://docs.github.com/organizations/managing-user-access-to-your-organizations-repositories/repository-roles-for-an-organization)]

Vale passar para uma organização (o plano Free existe) quando aparecer qualquer um destes motivos: segunda
pessoa com acesso parcial, fila de merge, um runner próprio para vários repositórios, segredos
compartilhados ou regras iguais em todos.

## Ruleset ou proteção de branch

Use **ruleset** no que for novo. É o mecanismo para onde o GitHub está levando as regras.

| | Ruleset | Proteção de branch |
|---|---|---|
| Alvo | Branches **ou tags**, por padrão de nome | Só branches |
| Várias na mesma branch | Sim, somam | Uma só vale |
| Quem consegue ver | Qualquer pessoa com leitura | Administradores |
| Desligar sem apagar | Sim | Não |
| Quem pode furar | Lista explícita: papel, time, app, pessoa, deploy key | Administradores, salvo se proibido |

Quando há várias, **todas** valem, e a versão mais restrita de cada regra vence. Limite: 75 por
repositório. [oficial: [About rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets)]

Desde outubro de 2026 dá para converter as proteções em Settings > Rulesets > "Import branch protection
rules", com revisão antes de criar.
[changelog: [20/10/2026](https://blog.github.com/changelog/2026-10-20-bulk-migrate-branch-protections-to-rulesets-for-a-repository/)]

O modo **Evaluate** (avalia sem bloquear) só existe no Enterprise. Nos outros planos, teste numa branch com
outro nome antes de apontar para a `main`.

### Regras que valem para quase todo projeto

**Branch principal:** exigir PR; exigir o check resumo, amarrado ao GitHub Actions; bloquear force push;
bloquear exclusão; ninguém na lista de exceção, nem o dono.

**Tags de versão:** bloquear atualização e exclusão de `v*`. É o que impede uma versão publicada de trocar
de conteúdo. Pela API:

```bash
gh api -X POST repos/DONO/REPO/rulesets --input - <<'JSON'
{
  "name": "tags de versão",
  "target": "tag",
  "enforcement": "active",
  "conditions": { "ref_name": { "include": ["refs/tags/v*"], "exclude": [] } },
  "rules": [ { "type": "update" }, { "type": "deletion" } ]
}
JSON
```

Isso muda a configuração do repositório: só com a aprovação do dono. Para desfazer:
`gh api -X DELETE repos/DONO/REPO/rulesets/ID`, ou mude `enforcement` para `disabled`.
[oficial: [REST, rules](https://docs.github.com/rest/repos/rules)]

Cuidados:

- Padrão de nome usa `fnmatch`: `*` não atravessa `/`. Use `releases/**/*` para subpastas.
- "Restrict creations" em tags impede também o workflow de criar a tag, a não ser que ele esteja na lista
  de exceção.
- **Exigir deploy com sucesso antes do merge** só faz sentido se o PR é publicado num ambiente de teste.
- Commit assinado obrigatório exige assinatura em **todos** os commits do PR, mesmo com squash.
- Push rulesets (barrar por caminho, extensão ou tamanho) pedem plano Team e repositório privado.

[oficial: [Available rules](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)]

## Políticas do Actions

Novidade de 2026, em Settings > Actions > **Policies**. São avaliadas **antes** de o workflow rodar.
[oficial: [About Actions policies](https://docs.github.com/en/actions/concepts/about-actions-policies)]

| Política | Para quê |
|---|---|
| **Restrict events** | Só os eventos da lista iniciam o workflow |
| **Restrict actors** | Só as pessoas e apps da lista iniciam |
| **Require lockfile** | Só roda workflow com as actions travadas em `actions.lock` |

- Cada política pode mirar arquivos de workflow específicos. Bom uso: só o dono inicia o de release e o de
  deploy.
- Existem em repositórios públicos, e em privados do Team para cima.
- Restringiu atores? Inclua `dependabot[bot]`, ou os PRs dele param.
- **Desde 02/12/2026, `pull_request_target` é bloqueado por padrão em repositório público** que não tenha
  uma política permitindo. Os privados não mudam. Workflow antigo que "parou de rodar" pode ser isso: veja
  Policy insights. [changelog: [02/12/2026](https://blog.github.com/changelog/2026-12-02-github-actions-will-block-pull-request-target-by-default-in-affected-public-repo/)]

Em Settings > Actions > **General** ficam as outras travas:

| Ajuste | Recomendação |
|---|---|
| Actions permitidas | GitHub, criadores verificados e uma lista curta de exceções |
| Exigir SHA completo | Ligar, se não usa o lockfile |
| Permissão padrão do `GITHUB_TOKEN` | Só leitura |
| Actions pode criar e aprovar PRs | Desligado, salvo necessidade |
| Workflows de PR de fork | "Require approval for all external contributors" se há runner próprio |
| Retenção de logs e artefatos | Padrão de 90 dias. Público vai até 90; privado, até 400 |

[oficial: [Actions settings](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/enabling-features-for-your-repository/managing-github-actions-settings-for-a-repository)]
