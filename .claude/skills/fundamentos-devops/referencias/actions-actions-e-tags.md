# GitHub Actions: actions e tags

Uma *action* é um programa pronto que um passo chama com `uses`. Ela roda com o mesmo poder do seu job: lê o código, o token e
os segredos que o job enxerga. Escolher action é escolher dependência.

"Tag" aparece em quatro lugares diferentes. Não confunda:

| Tag | Exemplo | Papel |
|---|---|---|
| De uma action | `actions/checkout@v7` | Que versão do código alheio vai rodar |
| Do seu repositório | `v1.4.2` | Marca um commit e pode disparar a release |
| De imagem | `ghcr.io/dono/app:1.4.2` | Aponta para uma imagem no registro |
| Rótulo de runner | `self-hosted`, `ubuntu-24.04` | Onde o job roda ([Runners](actions-runners.md)) |

## Como referenciar uma action

| Forma | Pode mudar? | Uso |
|---|---|---|
| `dono/acao@<SHA de 40 caracteres> # v4.2.1` | Não | Terceiros, sem lockfile |
| `dono/acao@v4` com `actions.lock` | Não, até você atualizar | **O melhor hoje:** legível e travado |
| `dono/acao@v4.2.1` | Sim, salvo release imutável | Melhor que nada |
| `dono/acao@v4` | Sim, de propósito | Só dono em quem você confia |
| `dono/acao@main` | A cada commit | Nunca |
| `docker://imagem@sha256:...` | Não | Imagem direta |
| `./.github/actions/x` | É o seu código | Precisa do checkout antes |
| `$/.github/actions/x` | É o seu commit | Sintaxe nova: aponta para o próprio repositório no commit em execução |

**Por que travar.** Tag de git é um ponteiro que o dono, ou quem roubar a conta dele, pode mover:

- Março de 2025, `tj-actions/changed-files`: a maioria das tags passou a apontar para um commit que imprimia segredos no log.
  Era usada em mais de 23 mil repositórios. [relato]
- Março de 2026, `aquasecurity/trivy-action`: 76 de 77 tags movidas. A única que escapou estava protegida por **release imutável**. Quem
  fixou por SHA um commit antigo ainda podia ser atingido: por dentro, ele chamava outra action pela tag. [oficial]

Travar em commit protege do primeiro caso. O segundo mostra por que travar também as dependências de dentro, com o lockfile.

**Travar não é auditar.** Se o commit fixado já era ruim, você travou o problema. E uma action travada pode baixar outra coisa ao
rodar.

## Lockfile de workflows

Disponível para todos desde 28/10/2026. O arquivo `.github/workflows/actions.lock` guarda o commit exato de cada action **e das
que ela usa por dentro**, o que o SHA no `uses` não cobre. [oficial]

```bash
gh extension install github/gh-actions-lock   # confira o dono: há cópias com o mesmo nome
gh actions-lock .github/workflows/ci.yml       # um workflow por vez, ou sem argumento para todos
git diff .github/workflows/actions.lock        # leia antes de aceitar
```

- No workflow adotado, toda action precisa estar no arquivo, e o commit precisa pertencer à branch ou tag anotada, o que barra
  commit escondido em fork.
- O Dependabot atualiza a entrada no mesmo PR.
- **Não cobre** workflow reutilizável chamado (`jobs.x.uses`: use SHA), imagem do runner nem o que a action baixa.
- `--relock` atualiza referência que andou. `--accept-moved` só depois de entender por que a história mudou, e nunca em robô.
- A política "Require lockfile" obriga o uso. Gere o arquivo **antes** de ligar.
- Actions locais com `./` pedem `--migrate-local-actions` (passa para `$/`) ou `--ignore-local-actions`.

## Manter atualizado

```yaml
version: 2
updates:
  - package-ecosystem: github-actions
    directory: /
    schedule:
      interval: weekly
    cooldown:
      default-days: 7
    groups:
      actions:
        patterns: ["*"]
```

Agrupar reduz PRs. A espera (*cooldown*) dá tempo de alguém descobrir versão maliciosa; correção de segurança não espera. O
Dependabot entende o comentário `# v4.2.1` ao lado do SHA. Alerta de vulnerabilidade **não** funciona para action fixada por SHA:
a atualização regular é o que protege. [oficial]

## Escolher uma action

- [ ] Dá para fazer com três linhas de shell ou com o `gh`? Então faça.
- [ ] Quem mantém? "Verified creator" confirma a identidade, não a qualidade.
- [ ] Li o código da versão que vou usar, inclusive o `dist/`?
- [ ] Que permissões ela pede? Precisa mesmo do token?
- [ ] Recebeu manutenção no último ano? Roda em `node24`?

**`actions/checkout` hoje (v7):** recusa baixar código de fork em `pull_request_target` e em `workflow_run`, salvo com
`allow-unsafe-pr-checkout: true`. A proteção foi levada às versões antigas, mas **quem fixou por SHA antigo não a recebeu**. Desde a
v6 o token fica fora do `.git/config`. Os padrões continuam `persist-credentials: true` e `fetch-depth: 1`: desligue o primeiro se
não vai fazer push, e use `fetch-depth: 0` se precisa de história ou tags. [oficial e relato]

## Escrever uma action

| Tipo | Roda em | Vantagem | Preço |
|---|---|---|---|
| Composta | Todos | YAML e shell, sem build | Um passo no log; `shell` obrigatório em cada `run` |
| JavaScript (`node24`) | Todos | Rápida; tem passo de limpeza (`post`) | `dist/` compilado no git |
| Docker | Só Linux | Qualquer linguagem | Lenta para começar |

Comece pela composta, dentro do próprio repositório:

```yaml
name: Preparar Rust
description: Instala a ferramenta e mostra a versão
inputs:
  versao:
    description: Versão do Rust
    default: stable
outputs:
  rustc:
    description: Versão instalada
    value: ${{ steps.ver.outputs.rustc }}
runs:
  using: composite
  steps:
    - shell: bash
      env:
        VERSAO: ${{ inputs.versao }}
      run: rustup toolchain install "$VERSAO" --profile minimal
    - id: ver
      shell: bash
      env:
        VERSAO: ${{ inputs.versao }}
      run: echo "rustc=$(rustc "+$VERSAO" --version)" >> "$GITHUB_OUTPUT"
```

- `required: true` **não** faz falhar: confira você e emita `::error::`.
- Composta não recebe `INPUT_*` nem enxerga `secrets`: o segredo entra por `inputs`.
- Entrada é sempre texto. `if: inputs.x` com `'false'` é verdadeiro.
- Teste com um workflow no próprio repositório, que a chama com `./`.

### Versionar a sua action

1. Publique cada versão com tag completa e **release imutável**: `v1.2.3`. Ela nunca muda.
2. Mantenha uma tag móvel `v1`, **sem release**, no último `v1.x.y`. O GitHub documenta esse par. [oficial]
3. Quebrou compatibilidade (tirou entrada, mudou padrão, exige permissão nova)? `v2`.
4. Mudar o nome do repositório quebra quem usa: actions não seguem redirecionamento.

## Tags do seu repositório e a esteira

```yaml
name: Release
on:
  push:
    tags: ["v[0-9]+.[0-9]+.[0-9]+"]
permissions:
  contents: read
jobs:
  conferir:
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0
          persist-credentials: false
      - name: A tag está na principal
        run: git merge-base --is-ancestor "$GITHUB_SHA" origin/main
      - name: A tag bate com a versão
        run: |
          versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
          test "v$versao" = "$GITHUB_REF_NAME"
```

- Tag dispara o workflow **do commit marcado**, não o da principal.
- Os filtros usam *glob*, não expressão regular: `v*` pega `vamos-ver`; `[0-9]+` e `.` funcionam como no exemplo.
- Tag anotada (`git tag -a`) guarda autor, data e mensagem; a leve é só um ponteiro. Prefira anotada ou assinada em release.
- Mover tag publicada é proibido: quem já baixou fica com outro conteúdo sob o mesmo nome. Proteja `v*` com um *ruleset*
  (skill `fundamentos-github`).
- Mais de três tags num só push não disparam nada.
- Tag criada com `GITHUB_TOKEN` não dispara a release.
- Vários produtos no repositório: prefixo por produto (`android-v1.2.0`) e um filtro para cada.

## Tags de imagem

A `docker/metadata-action` gera as tags a partir do evento:

| Regra | Em `v1.4.2` | Em push na `main` |
|---|---|---|
| `type=semver,pattern={{version}}` | `1.4.2` | nada |
| `type=semver,pattern={{major}}.{{minor}}` | `1.4` | nada |
| `type=ref,event=branch` | nada | `main` |
| `type=sha` | `sha-1a2b3c4` | `sha-1a2b3c4` |

Faça o deploy pela tag do commit ou pelo digest, nunca por `main` ou `latest`: só assim dá para saber o que está no ar e voltar.

Fontes deste capítulo: [bibliografia](bibliografia.md#github-actions-actions-e-tags).
