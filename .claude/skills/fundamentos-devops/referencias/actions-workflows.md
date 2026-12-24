# GitHub Actions: workflows

Atenção: esta parte muda todo mês. Confirme sintaxe nova na
[referência oficial](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax).

## As peças

**Evento** dispara um **workflow** (arquivo em `.github/workflows/`), que tem **jobs**. Cada job roda num **runner** próprio, em
paralelo salvo se houver `needs`, e tem **passos** em ordem. Um passo é um comando (`run`) ou uma **action** (`uses`).

Os exemplos citam actions pela tag para ficarem legíveis. Num repositório de verdade, trave-as
([como](actions-actions-e-tags.md#como-referenciar-uma-action)).

- Entre passos do mesmo job, o disco é o mesmo. Entre jobs, nada passa sozinho: use `outputs`, artefato ou cache.
- Cada passo é um processo novo. Variável exportada morre no fim dele; use `$GITHUB_ENV`.

```yaml
name: CI
on:
  pull_request:
  push:
    branches: [main]

permissions:
  contents: read

concurrency:
  group: ci-${{ github.workflow }}-${{ github.event_name }}-${{ github.ref }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}

defaults:
  run:
    shell: bash

jobs:
  testes:
    runs-on: ubuntu-24.04
    timeout-minutes: 20
    steps:
      - uses: actions/checkout@v7
        with:
          persist-credentials: false
      - run: cargo test --workspace --locked
```

## Eventos

| Evento | Código que roda | Cuidado |
|---|---|---|
| `pull_request` | Merge do PR com a base (`refs/pull/N/merge`) | Não roda com conflito. De fork: token de leitura, sem segredos. Commit real: `github.event.pull_request.head.sha` |
| `push` | O commit enviado | Mais de 3 tags no mesmo push não disparam nada |
| `workflow_dispatch` | A branch escolhida | O arquivo precisa existir na branch padrão. Até 25 entradas |
| `schedule` | Último commit da branch padrão | Veja abaixo |
| `workflow_call` | Contexto de quem chamou | Workflow reutilizável |
| `workflow_run` | Branch padrão, com privilégio | Encadear após outro. Trate o artefato do outro como suspeito |
| `repository_dispatch` | Branch padrão | Disparo por API, com dados próprios |
| `release` | A tag da release | Use `published`: pega também as de pré-lançamento |
| `merge_group` | O grupo da fila de merge | Obrigatório se há fila de merge |
| `pull_request_target` | Branch padrão, **com segredos** | Perigoso. Bloqueado por padrão em repositório público desde 02/12/2026 ([detalhes](actions-seguranca.md)) |

[oficial]

**Agendamento.** Intervalo mínimo de 5 minutos, em UTC, ou no fuso do campo `timezone`. Pode atrasar ou ser descartado com
carga alta, e em repositório público desliga após 60 dias sem atividade. [oficial] No Call, o agendado para segunda às 9h UTC
começou às 18h37 em 21/12/2026 e só na terça às 6h08 na semana anterior. [medido] Fuja do minuto 0 e não dependa da hora.

**Evento criado pelo `GITHUB_TOKEN` não dispara outro workflow**, para evitar laço. Exceções: `workflow_dispatch` e
`repository_dispatch`. PR aberto ou atualizado com ele gera runs que esperam aprovação. Para disparar normalmente, use token de
um GitHub App. [oficial] É a causa clássica de "criei a tag pelo workflow e a release não rodou".

**Filtros.** `branches`, `tags` e `paths`, com `!` para excluir (a ordem importa). Filtro de caminho não vale para push de tag. Se
um workflow obrigatório é pulado por filtro, o check fica **pendente** e trava o PR. Saída: deixe o workflow rodar sempre e pule
o **job** com `if`; job pulado conta como sucesso.

## Contextos e expressões

| Contexto | Traz |
|---|---|
| `github` | Evento, commit, branch, quem disparou |
| `vars` / `secrets` | Variáveis de configuração / segredos |
| `env`, `inputs` | Variáveis do workflow, entradas |
| `steps`, `needs` | Saídas de passos e de jobs anteriores |
| `matrix`, `runner`, `job` | Combinação, máquina, job atual |

- `runs-on` e o `if` do **job** não enxergam `env` nem `secrets`. Use `vars`.
- Comparar texto ignora maiúsculas. Vazio, `0` e `null` são falsos; o texto `'false'` é **verdadeiro**. Saída de passo é sempre
  texto: compare com `== 'true'`.
- `A && B || C` devolve C quando B é falso ou vazio. Para escolher valores, a função `case(condição, valor, ..., padrão)` evita
  a armadilha.
- `if` sem função de estado leva um `success()` implícito. Para rodar após falha: `failure()`. Para rodar sempre menos no
  cancelamento: `!cancelled()`. Deixe `always()` só para limpeza e resumo, porque ele ignora o cancelamento.
- Um `if` que começa com `!` precisa de `${{ }}` ou aspas, por causa do YAML.

## Passar dados

```yaml
name: Dados entre jobs
on: workflow_dispatch
permissions:
  contents: read
jobs:
  versao:
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    outputs:
      numero: ${{ steps.ler.outputs.numero }}
    steps:
      - id: ler
        run: echo "numero=1.4.2" >> "$GITHUB_OUTPUT"
  usar:
    needs: versao
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    steps:
      - env:
          NUMERO: ${{ needs.versao.outputs.numero }}
        run: |
          echo "Versão $NUMERO" >> "$GITHUB_STEP_SUMMARY"
          echo "::notice title=Versão::$NUMERO"
```

- `$GITHUB_OUTPUT`: saída do passo. `$GITHUB_ENV`: variável para os próximos passos. `$GITHUB_PATH`: pasta no PATH.
- Saídas: 1 MB por job, 50 MB por run. Resumo: 1 MiB por passo.
- `::add-mask::valor` esconde no log, só dali em diante. `::group::nome` dobra o log.
- Valor de várias linhas usa `nome<<DELIMITADOR`, e o delimitador não pode aparecer no conteúdo: gere um aleatório se o texto
  vem de fora.

## O shell

| Escrito | Executado |
|---|---|
| Nada (Linux, macOS) | `bash -e`, **sem** `pipefail` |
| `shell: bash` | `bash --noprofile --norc -eo pipefail` |
| Nada (Windows) | `pwsh` |

[oficial] Sem `pipefail`, `teste | tee log` fica verde com o teste falhando. Ponha `shell: bash` em `defaults`. No `pwsh`, só o código
do último comando externo decide: confira `$LASTEXITCODE` depois de cada um importante.

## Matriz

```yaml
name: Matriz
on: pull_request
permissions:
  contents: read
jobs:
  testes:
    name: testes (${{ matrix.sistema }})
    runs-on: ${{ matrix.sistema }}
    timeout-minutes: 30
    strategy:
      fail-fast: false
      max-parallel: 4
      matrix:
        sistema: [ubuntu-24.04, windows-2025]
        rust: [stable]
        include:
          - sistema: ubuntu-24.04
            rust: beta
    steps:
      - env:
          RUST: ${{ matrix.rust }}
        run: rustup toolchain install "$RUST" --profile minimal
```

Até 256 jobs por run. `fail-fast` é ligado por padrão e cancela as irmãs na primeira falha: desligue quando quer ver o quadro
todo. Matriz dinâmica: um job gera JSON e o outro lê com `fromJSON`. Só multiplique o que já falhou diferente.

## Concorrência

- Um grupo roda **um por vez**. O próximo espera; se chega outro, o que esperava é cancelado e substituído.
- `cancel-in-progress: true` cancela também o que está rodando.
- `queue: max` guarda até 100 em ordem de chegada, e não combina com cancelar. [oficial]

| Uso | Grupo | Cancelar? |
|---|---|---|
| CI de PR | workflow + evento + ref | Sim |
| CI da principal | igual | Não, se cada commit precisa de resultado |
| Agendado pesado | próprio | Não |
| Deploy | ambiente | **Nunca**; `queue: max` se todo pedido deve rodar |

**Armadilha:** push na principal e agendamento têm a mesma `github.ref`. Sem o evento no grupo, um cancela o outro. Aconteceu no
Call ([caso](call.md#o-que-já-se-sabe-que-falta)).

**Cancelar leva tempo:** o processo recebe SIGINT, após 7,5 s SIGTERM, após mais 2,5 s é morto; o servidor força tudo em 5
minutos. [oficial] Passo de limpeza com `always()` precisa ser curto.

## O job que resume

```yaml
name: Portões
on: pull_request
permissions:
  contents: read
jobs:
  lint:
    runs-on: ubuntu-24.04
    timeout-minutes: 10
    steps:
      - run: echo lint
  testes:
    runs-on: ubuntu-24.04
    timeout-minutes: 20
    steps:
      - run: echo testes
  ci-ok:
    if: always()
    needs: [lint, testes]
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    steps:
      - env:
          RESULTADOS: ${{ toJSON(needs) }}
        run: jq -e 'all(.[]; .result == "success")' <<<"$RESULTADOS"
```

Sem `if: always()`, uma falha faz o `ci-ok` ser **pulado**, e pulado conta como aprovado. Sem conferir os resultados, ele aprova
tudo. Se um job pode ser pulado de propósito, aceite `skipped` só para ele.

## Cache e artefato

| | Cache | Artefato |
|---|---|---|
| Para quê | Acelerar; pode sumir | Entregar um resultado |
| Vida | 7 dias sem uso; 10 GB por repositório incluídos | 90 dias por padrão; ajuste `retention-days` |
| Confiança | Nunca publique a partir dele | Some-lhe um atestado se for publicar |

- Chave exata primeiro, depois `restore-keys` por prefixo, o mais recente. Ponha sistema, versão da ferramenta e
  `hashFiles('**/Cargo.lock')`.
- Um run lê o cache da própria branch, da base do PR e da padrão. O salvo por um PR só serve a ele: **aqueça na principal**.
- Eventos de pouca confiança (`pull_request_target`, `issue_comment`, `workflow_run`) só leem o cache da branch padrão. A chave
  `cache-mode` (`read`, `write`, `write-only`, `none`) ajusta por workflow ou job. [oficial]
- Artefato sai em zip. `upload-artifact` v7 com `archive: false` envia o arquivo puro, e o download pede a v8 da outra action.

## Reaproveitar

| Forma | Reaproveita | Use quando |
|---|---|---|
| Script no repositório | Comandos | Sempre a primeira opção: roda na sua máquina |
| Âncora YAML (`&nome`, `*nome`) | Trecho do mesmo arquivo | Bloco repetido, como `services` |
| Action composta | Passos | Preparação igual em vários jobs |
| Workflow reutilizável | Jobs inteiros | Mesma esteira em vários repositórios |

Reutilizável: até 10 níveis e 50 arquivos únicos por run; o `env` de quem chama **não** passa; o token só pode perder permissão;
segredo vai nominal (evite `secrets: inherit`). [oficial]

## Passos em paralelo no mesmo job

Desde junho de 2026: `background: true` num passo com `id`, depois `wait: id` ou `wait-all:`, `cancel: id`, ou o atalho `parallel:` com uma
lista de passos. [oficial] Análises de terceiros citam no máximo 10 ao mesmo tempo, saídas visíveis só depois do `wait` e falha que
aparece no `wait`; confira na referência. [relato] Bom para preparações que esperam rede. Para trabalho de CPU, eles disputam
os mesmos núcleos. O `actionlint` 1.7.12 ainda acusa erro nessas chaves.

## Limites que aparecem na prática

| Limite | Valor |
|---|---|
| Job em runner do GitHub | 6 h (também o padrão do `timeout-minutes`: 360) |
| Job em runner próprio | 5 dias; 24 h na fila |
| Run inteiro | 35 dias |
| Jobs ao mesmo tempo, plano Free | 20, sendo 5 macOS |
| Tentativas por run | 50 |
| Arquivo de workflow | 500 KB |
| API com `GITHUB_TOKEN` | 1.000 pedidos por hora por repositório |

[oficial, consultado entre novembro e dezembro de 2026]

## Investigar um run que falhou

1. Leia o **primeiro** erro, não o último.
2. "Set up job" mostra runner, imagem, permissões do token e commit de cada action.
3. Compare com o último run verde: commit, imagem, versão de action, cache.
4. Rode de novo com log detalhado ("Enable debug logging").
5. Reproduza com o mesmo comando. Por isso a lógica fica em script.
6. Verifique githubstatus.com antes de caçar um defeito que não é seu.

`actionlint` acha erro de sintaxe, tipo e expressão, e passa o ShellCheck nos `run`. `zizmor` acha risco de segurança. Rode os dois.

Fontes deste capítulo: [bibliografia](bibliografia.md#github-actions-workflows).
