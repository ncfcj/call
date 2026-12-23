# GitHub Actions: integrações

## Quem é o workflow para o outro lado

Escolha a identidade antes da ferramenta. Da melhor para a pior:

| Identidade | Vida | Use para | Limite |
|---|---|---|---|
| `GITHUB_TOKEN` | O job | O próprio repositório | Só ele; não dispara outros workflows |
| OIDC | Minutos | Nuvem, registro de pacote, GitHub App | O outro lado precisa aceitar |
| Token de GitHub App | 1 hora | Outros repositórios; disparar workflows | Criar e instalar um App |
| *Deploy key* | Até revogar | Git de **um** repositório | Leitura, sempre que der |
| Token pessoal *fine-grained* | Até vencer | Quando nada acima serve | Preso a uma pessoa |
| Token pessoal clássico | Até vencer | Evite | Alcança tudo que a pessoa alcança |

## Nuvem sem segredo: OIDC

O GitHub assina um token que diz "sou o repositório X, na branch Y, no ambiente Z". A nuvem confere a assinatura e entrega uma
credencial curta. Nada fica guardado.

```yaml
name: Nuvem
on:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  publicar:
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    environment: producao
    permissions:
      contents: read
      id-token: write
    steps:
      - name: Ver o que o token afirma (sem imprimir o token)
        run: |
          token=$(curl -sSf -H "Authorization: bearer $ACTIONS_ID_TOKEN_REQUEST_TOKEN" \
            "$ACTIONS_ID_TOKEN_REQUEST_URL&audience=teste" | jq -r .value)
          python3 - "$token" <<'PY'
          import base64, json, sys
          corpo = sys.argv[1].split(".")[1]
          dados = json.loads(base64.urlsafe_b64decode(corpo + "=" * (-len(corpo) % 4)))
          print({c: dados[c] for c in ("sub", "aud", "repository_id", "ref")})
          PY
```

Na prática, use a action oficial da nuvem. O exemplo serve para descobrir o `sub` ao configurar a confiança.

- **A regra de confiança é a segurança.** Exija repositório **e** ambiente ou branch. Aceitar `repo:dono/*` abre para qualquer
  repositório seu.
- O formato do `sub` mudou: repositório criado, renomeado ou transferido depois de 15/07/2026 usa
  `repo:dono@ID/repo@ID:...`. Os números impedem que alguém registre um nome abandonado. Os antigos podem aderir. [oficial]
- `id-token: write` só permite pedir o token. Não dá escrita em nada.
- crates.io, npm e PyPI aceitam publicar assim (*trusted publishing*), sem token guardado.

## GitHub App como robô

Use quando precisa alcançar outro repositório ou fazer o evento disparar outros workflows. `actions/create-github-app-token` gera um token
de 1 hora, limitado ao que o App pode.

- Desde 18/12/2026, em prévia, a action (v3.5.0 ou mais nova) troca o OIDC pelo token **sem chave privada**, só para App privado de
  organização. [oficial] Em conta pessoal, a chave ainda fica em segredo.
- Peça só os repositórios e permissões do caso, nas entradas da action.
- Token de App hoje tem cerca de 520 caracteres: coluna ou cabeçalho pensado para 40 corta. [oficial]

## Ambientes e deployments

`environment: producao` no job liga três coisas: segredos daquele ambiente, regras (aprovação, espera, branches e tags aceitas) e o
histórico em Deployments. Em Free, Pro e Team, aprovação e espera só valem em repositório público. [oficial] Os detalhes ficam na
`fundamentos-github`.

**Deploy puxado**, para servidor sem porta aberta: o workflow confere o commit e cria o deployment pela API; o servidor consulta, publica e
grava o estado (`in_progress`, `success`, `failure`). A credencial do servidor nunca chega ao GitHub. É o desenho do Call
([caso](call.md)).

## Registros e pacotes

| Destino | Como autenticar |
|---|---|
| ghcr.io | `GITHUB_TOKEN` com `packages: write` |
| Docker Hub | Token de acesso; runner próprio sofre limite de downloads |
| crates.io, npm, PyPI | OIDC (*trusted publishing*) |
| AWS, Google Cloud, Azure | OIDC |

Ligue a imagem ao repositório com o rótulo `org.opencontainers.image.source`: ela herda acesso e aparece na página dele.

## Conversar com o mundo

| Direção | Mecanismo |
|---|---|
| Sistema externo inicia um workflow | `workflow_dispatch` ou `repository_dispatch` pela API |
| Um repositório avisa outro | `repository_dispatch` com token de App |
| Workflow avisa uma pessoa | E-mail do GitHub (padrão), webhook do Discord, Slack ou ntfy |
| Sistema externo reage a eventos | *Webhook* do repositório; confira a assinatura `X-Hub-Signature-256` |
| Resultado externo no PR | *Commit status* ou *check run* |

**Aviso que presta:** só a principal, a release e o agendado; só falha e a volta ao normal; com link para o run. Exemplo, sem action de
terceiros:

```yaml
name: Aviso de falha
on:
  workflow_run:
    workflows: [CI]
    types: [completed]
    branches: [main]
permissions: {}
jobs:
  avisar:
    if: github.event.workflow_run.conclusion == 'failure'
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    steps:
      - env:
          WEBHOOK: ${{ secrets.WEBHOOK_AVISOS }}
          LINK: ${{ github.event.workflow_run.html_url }}
        run: |
          jq -n --arg t "A CI da principal falhou: $LINK" '{content: $t}' |
            curl -sSf --retry 3 -H 'Content-Type: application/json' --data @- "$WEBHOOK"
```

Este `workflow_run` é seguro porque não baixa nem executa nada do run que o disparou.

## Robôs de dependência

- **Dependabot:** nativo. Os workflows dele recebem token de leitura e **só os segredos cadastrados na seção do Dependabot**. Se a CI precisa
  de um segredo, cadastre-o lá também, ou todo PR dele falha.
- **Renovate:** mais regras, várias plataformas. Vale quando o Dependabot não dá conta.
- *Automerge* só para correção pequena, com testes bons e espera de alguns dias.

## Agentes de IA na esteira

Desde outubro de 2026, os *Agentic Workflows* do GitHub transformam instruções em Markdown num workflow comum. [oficial] Vale para eles e
para qualquer agente:

- Texto de issue, PR e log é **dado de desconhecido**. Um agente que o lê e tem token de escrita pode ser mandado por ele.
- Leitura por padrão. Escrita por uma saída estreita e conferida (abrir PR, nunca empurrar na principal).
- Limite de tempo e de gasto. Pessoa aprova o merge e a publicação.

## Escolher uma integração

- [ ] Resolve um problema que já aconteceu?
- [ ] O `gh` ou um `curl` bastam?
- [ ] Que credencial guarda, onde, e quem a troca?
- [ ] Se o serviço cair, a entrega para? Deveria?
- [ ] Rodar duas vezes duplica algo?

Fontes deste capítulo: [bibliografia](bibliografia.md#github-actions-integrações).
