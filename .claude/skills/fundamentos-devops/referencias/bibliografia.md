# Bibliografia

Páginas consultadas em 23/12/2026, algumas por cópia guardada de outubro a dezembro. Os livros são indicação de estudo: as ideias
aparecem resumidas com as nossas palavras.

## Cultura e pesquisa

**Livros**
- *The DevOps Handbook*, 2ª ed., Kim, Humble, Debois, Willis e Forsgren (2021). As Três Maneiras na prática.
- *Accelerate*, Forsgren, Humble e Kim (2018). A pesquisa por trás das métricas.
- *The Phoenix Project*, Kim, Behr e Spafford (2013). O problema contado como romance; bom começo.
- *Team Topologies*, 2ª ed., Skelton e Pais (2025).

**Páginas**
- As Três Maneiras: https://itrevolution.com/the-three-ways-principles-underpinning-devops/
- DORA, métricas: https://dora.dev/guides/dora-metrics/ e a história delas: https://dora.dev/guides/dora-metrics/history/
- DORA, trunk-based: https://dora.dev/capabilities/trunk-based-development/
- DORA, aprovação de mudanças: https://dora.dev/capabilities/streamlining-change-approval/
- DORA 2025, IA no desenvolvimento: https://services.google.com/fh/files/misc/2025_state_of_ai_assisted_software_development.pdf
- DORA 2026, retorno da IA (modelo com muita incerteza): https://services.google.com/fh/files/misc/dora-roi-of-ai-assisted-software-development-2026.pdf
- Team Topologies, resumo de Martin Fowler: https://martinfowler.com/bliki/TeamTopologies.html

## Integração, entrega e ciclo de vida

**Livros**
- *Continuous Delivery*, Humble e Farley (2010). A base de esteira, artefato único e volta.
- *Release It!*, 2ª ed., Nygard (2018). Padrões de estabilidade.
- *Refactoring Databases*, Ambler e Sadalage (2006). Mudança de esquema em etapas.
- *Modern Software Engineering*, Farley (2021).

**Páginas**
- Integração contínua, Martin Fowler: https://martinfowler.com/articles/continuousIntegration.html
- Entrega contínua: https://martinfowler.com/bliki/ContinuousDelivery.html
- Mudança paralela: https://martinfowler.com/bliki/ParallelChange.html
- Feature toggles, Pete Hodgson: https://martinfowler.com/articles/feature-toggles.html
- DORA, mudança de banco: https://dora.dev/capabilities/database-change-management/
- PostgreSQL, `ALTER TABLE`: https://www.postgresql.org/docs/current/sql-altertable.html
- Canário, SRE Workbook: https://sre.google/workbook/canarying-releases/
- SemVer: https://semver.org/lang/pt-BR/ e Conventional Commits: https://www.conventionalcommits.org/
- Espera antes de atualizar: https://github.blog/changelog/2026-07-14-dependabot-version-updates-introduce-default-package-cooldown/ e,
  para outras ferramentas, https://cooldowns.dev/

## Infraestrutura

- *Infrastructure as Code*, 3ª ed., Kief Morris (2025).
- The Twelve-Factor App: https://12factor.net/
- OpenGitOps: https://opengitops.dev/
- Docker, boas práticas de build: https://docs.docker.com/build/building/best-practices/
- AWS, estratégias de recuperação: https://docs.aws.amazon.com/wellarchitected/latest/framework/rel_planning_for_recovery_disaster_recovery.html

## Operação

- *Site Reliability Engineering* (2016): https://sre.google/sre-book/table-of-contents/
  - Sinais de ouro: https://sre.google/sre-book/monitoring-distributed-systems/
  - SLO: https://sre.google/sre-book/service-level-objectives/
  - Postmortem: https://sre.google/sre-book/postmortem-culture/
  - Engenharia de release: https://sre.google/sre-book/release-engineering/
- *The Site Reliability Workbook* (2018): SLO na prática, https://sre.google/workbook/implementing-slos/, e a relação com DevOps,
  https://sre.google/workbook/how-sre-relates/
- *Observability Engineering*, Majors, Fong-Jones e Miranda (2022).
- Método USE, Brendan Gregg: https://www.brendangregg.com/usemethod.html
- *How Complex Systems Fail*, Richard Cook: https://how.complexsystems.fail/

## Segurança da cadeia

- OWASP Top 10 de CI/CD: https://owasp.org/www-project-top-10-ci-cd-security-risks/
- SLSA 1.2, níveis de build: https://slsa.dev/spec/v1.2/build-track-basics
- NIST SSDF: https://csrc.nist.gov/projects/ssdf
- CISA KEV, vulnerabilidades exploradas: https://www.cisa.gov/known-exploited-vulnerabilities-catalog
- `cargo-deny`: https://embarkstudios.github.io/cargo-deny/
- Casos: [tj-actions](https://www.stepsecurity.io/blog/harden-runner-detection-tj-actions-changed-files-action-is-compromised),
  [TanStack](https://safedep.io/tanstack-github-actions-cache-poisoning/),
  [Trivy, aviso oficial](https://github.com/aquasecurity/trivy/security/advisories/GHSA-69fq-xp46-6x23),
  [outros de 2026](https://www.ajayk.sh/blog/github-actions-security-2026-supply-chain/)

## GitHub Actions: workflows

- Sintaxe: https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax
- Eventos: https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows
- Disparar um workflow por outro, filtros: https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow
- Contextos: https://docs.github.com/en/actions/reference/workflows-and-actions/contexts
- Expressões: https://docs.github.com/en/actions/reference/workflows-and-actions/expressions
- Comandos: https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-commands
- Cache: https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching
- Reaproveitar: https://docs.github.com/en/actions/reference/workflows-and-actions/reusing-workflow-configurations
- Cancelamento: https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-cancellation
- Limites: https://docs.github.com/en/actions/reference/limits
- Passos em paralelo: https://github.blog/changelog/2026-06-25-actions-steps-can-now-be-run-in-parallel/ e as regras, em análise de
  terceiros: https://runs-on.com/github-actions/parallel-steps/
- Artefato sem zip: https://github.blog/changelog/2026-02-26-github-actions-now-supports-uploading-and-downloading-non-zipped-artifacts/
- `actionlint`: https://github.com/rhysd/actionlint

## GitHub Actions: runners

- Do GitHub: https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- Próprios: https://docs.github.com/en/actions/reference/runners/self-hosted-runners
- Remoção automática: https://docs.github.com/en/actions/how-tos/manage-runners/self-hosted-runners/remove-runners
- Preços: https://docs.github.com/en/billing/reference/actions-runner-pricing
- Mudança de preços de 2026 e adiamento: https://github.com/resources/insights/2026-pricing-changes-for-github-actions
- Versão mínima: https://github.blog/changelog/2026-06-12-github-actions-minimum-version-enforcement-timeline-for-self-hosted-runners/
- Teste do prazo de versão: https://devops-daily.com/posts/github-self-hosted-runner-version-window
- Migração dos rótulos `-latest`: https://hidekazu-konishi.com/entry/github_hosted_runner_label_migrations.html
- Saída do Node 20: https://dev.to/devopsdaily/github-actions-removed-node-20-find-every-node20-action-you-still-run-1eai

## GitHub Actions: actions e tags

- Metadados de uma action: https://docs.github.com/en/actions/reference/workflows-and-actions/metadata-syntax
- Tags e releases imutáveis de uma action: https://docs.github.com/en/actions/how-tos/create-and-publish-actions/using-immutable-releases-and-tags-to-manage-your-actions-releases
- Lockfile, conceito: https://docs.github.com/en/actions/concepts/security/workflow-dependency-lockfiles
- Lockfile, uso: https://docs.github.com/en/actions/how-tos/secure-your-work/lock-workflow-dependencies
- `actions/checkout`: https://github.com/marketplace/actions/checkout
- `docker/metadata-action`: https://github.com/docker/metadata-action

## GitHub Actions: segurança

- Uso seguro: https://docs.github.com/en/actions/reference/security/secure-use
- `pull_request_target`: https://docs.github.com/en/actions/reference/security/securely-using-pull_request_target
- Bloqueio de dezembro de 2026: https://github.blog/changelog/2026-11-02-pull_request_target-blocked-by-default-december-2/
- Políticas de execução: https://docs.github.com/en/actions/how-tos/administer/control-workflow-execution
- Aprovar PR de fork: https://docs.github.com/en/actions/how-tos/manage-workflow-runs/approve-runs-from-forks
- Segredos: https://docs.github.com/en/actions/reference/security/secrets
- Atestados: https://docs.github.com/en/actions/concepts/security/artifact-attestations
- `zizmor`: https://docs.zizmor.sh/

## GitHub Actions: integrações

- OIDC: https://docs.github.com/en/actions/reference/security/oidc
- GitHub App sem chave: https://github.blog/changelog/2026-12-18-github-apps-now-trust-actions-workflows-as-credentials/
- Formato novo do token de App: https://github.blog/changelog/2026-10-02-stateless-github-app-installation-tokens-rolled-out
- Ambientes: https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments
- Publicar imagens: https://docs.github.com/en/actions/tutorials/publish-packages/publish-docker-images
- Agentic Workflows: https://github.blog/changelog/2026-10-28-github-agentic-workflows-generally-available
- Novidades do Actions: https://github.blog/changelog/label/actions/

## Onde as fontes discordam

| Assunto | Divergência | O que adotamos |
|---|---|---|
| Prazo para atualizar o runner | Anúncio: 30 dias. Referência: 63. Teste: cerca de 64 | 30 |
| Volta do checkout seguro às versões antigas | Um relato diz 16/07/2026, outro 20/07 | Não citamos o dia |
| Quantos commits por dia é "contínuo" | Fowler e DORA: ao menos um por pessoa | Um |
