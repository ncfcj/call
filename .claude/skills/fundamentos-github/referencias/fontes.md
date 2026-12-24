# Fontes

Pesquisa de 23/12/2026. As páginas do GitHub foram lidas em cópias de outubro a dezembro de 2026; o GitHub
muda a documentação sem aviso, então confira a página antes de decidir por um número.

## O que ler primeiro

1. [Secure use reference](https://docs.github.com/en/actions/reference/security/secure-use): se for ler só uma.
2. [About rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets) e [Available rules](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets).
3. [Deployments and environments](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments).
4. [Immutable releases](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases).
5. [Pro Git](https://git-scm.com/book/en/v2), capítulos 2, 3 e 10.

## Lidas nesta pesquisa

Cada capítulo traz o link ao lado da afirmação. As que sustentam mais de um:

- **Documentação do GitHub:** repositórios, pull requests, rulesets, Actions, segurança, Packages, REST,
  webhooks, Apps e cobrança (`docs.github.com`).
- **GitHub Changelog, 2026:** [lockfiles](https://blog.github.com/changelog/2026-10-28-github-actions-workflow-lockfiles-are-generally-available/),
  [políticas de execução](https://github.blog/changelog/2026-09-17-workflow-execution-protections-in-github-actions-generally-available/),
  [bloqueio do `pull_request_target`](https://blog.github.com/changelog/2026-11-02-pull_request_target-blocked-by-default-december-2/),
  [exceção por pessoa nas rulesets](https://blog.github.com/changelog/2026-05-07-repository-rulesets-user-bypass-and-branch-renaming/),
  [App com OIDC](https://blog.github.com/changelog/2026-12-18-github-apps-now-trust-actions-workflows-as-credentials/) e
  [tokens curtos no `gh`](https://blog.github.com/changelog/2026-12-16-github-cli-expiring-tokens-by-default-for-new-logins-ga/).
- **Plano do GitHub para a segurança do Actions:** [roteiro de 2026](https://blog.github.com/news-insights/product-news/whats-coming-to-our-github-actions-2026-security-roadmap/).
  Já saíram o lockfile e as políticas. Firewall de saída e segredos com escopo estavam previstos: confira.
- **Incidentes:** [tj-actions](https://github.com/advisories/ghsa-mrrh-fwg8-r2c3) e [Trivy](https://github.com/aquasecurity/trivy/security/advisories/GHSA-69fq-xp46-6x23), nos avisos oficiais.
- **Pesquisa e padrões:** [DORA, trunk-based development](https://dora.dev/capabilities/trunk-based-development/), [SemVer 2.0.0](https://semver.org/), [OpenSSF Scorecard](https://github.com/ossf/scorecard/blob/main/docs/checks.md).
- **Livro, capítulos lidos no site oficial:** Scott Chacon e Ben Straub, *Pro Git*, 2ª ed.: [tags](https://git-scm.com/book/en/v2/Git-Basics-Tagging) e [rebase](https://git-scm.com/book/en/v2/Git-Branching-Rebasing).

## Indicação de leitura, não lida nesta pesquisa

Nenhuma afirmação dos capítulos se apoia nestes livros:

- Michael Kaufmann, Rob Bos e Marcel de Vries, *GitHub Actions in Action* (Manning).
- Brent Laster, *Learning GitHub Actions* (O'Reilly).
- Michael Kaufmann, *Accelerate DevOps with GitHub* (Packt).
- Jez Humble e David Farley, *Continuous Delivery* (Addison-Wesley).
- Nicole Forsgren, Jez Humble e Gene Kim, *Accelerate* (IT Revolution).

## Medições nossas, de 23/12/2026

Todas só de leitura, na API do `ncfcj/call`:

| O que | Resultado |
|---|---|
| `304` gasta a cota? | Não: `x-ratelimit-used` ficou em 75 |
| `created_at` da release v0.28.0 | Igual ao horário do commit; publicada 38 minutos depois |
| Status `inactive` nos deployments antigos | Nenhum, nos 8 mais recentes, apesar da documentação |
| `merge_commit_sha` na API `2026-03-10` | Ausente, como avisado |

## Onde as fontes discordam

- **Cota do Actions:** a página de planos fala em minutos; a de cobrança, em dólares. Vale a de cobrança.
- **"Latest":** a API diz que `make_latest` é `true` por padrão; a tela e o `gh` dizem que é automático. Por isso
  a recomendação é sempre declarar.
- **Lockfile:** o guia do Enterprise ainda dizia "prévia" em outubro; o changelog do dia 28 anuncia a versão
  final em todos os planos.
