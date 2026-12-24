# API, webhooks e GitHub Apps

## Escolher o jeito de integrar

| Preciso de | Use |
|---|---|
| Um comando no terminal ou num workflow | `gh`, e `gh api` para o que não tem comando |
| Reagir a algo **dentro** do repositório | Workflow do Actions |
| Reagir **fora** do GitHub, na hora | Webhook |
| Saber de mudanças sem porta aberta | Consulta periódica com `ETag` |
| Iniciar um workflow de fora | `workflow_dispatch`, ou `repository_dispatch` com dados livres |
| Serviço permanente, vários repositórios, identidade própria | GitHub App |
| Ler muitos objetos ligados numa chamada | GraphQL |

## REST: o básico bem feito

```bash
curl -fsS --max-time 20 \
  -H "Authorization: Bearer $GITHUB_TOKEN" \
  -H "Accept: application/vnd.github+json" \
  -H "X-GitHub-Api-Version: 2026-03-10" \
  https://api.github.com/repos/DONO/REPO/releases/latest
```

**Mande sempre a versão.** Sem o cabeçalho, vale a `2022-11-28`, que acaba em **10/03/2028**. Uma versão
encerrada responde `410 Gone`. [oficial: [API versions](https://docs.github.com/en/rest/about-the-rest-api/api-versions?apiVersion=2026-03-10)]

O que mais muda na `2026-03-10`, a atual:

- `merge_commit_sha` **sai** da resposta de PR.
- Iniciar um workflow responde `200` com os dados da execução, e não mais `204` vazio.
- `assignee` sai; use `assignees`.
- `rate` sai de `/rate_limit`; use `resources.core`.

[oficial: [Breaking changes](https://docs.github.com/en/rest/about-the-rest-api/breaking-changes?apiVersion=2026-03-10)]

### Limites

| Quem chama | Por hora |
|---|---|
| Sem login | 60 por IP |
| Pessoa ou token | 5.000 |
| `GITHUB_TOKEN` no Actions | 1.000 por repositório |
| GitHub App instalado | 5.000 ou mais |

Há também limites secundários: 100 chamadas ao mesmo tempo, 900 pontos por minuto (leitura vale 1, escrita
vale 5) e 80 criações de conteúdo por minuto. [oficial: [Rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api?apiVersion=2026-03-10)]

**60 por hora sem login é por IP.** Um app instalado que consulta a API sem token divide essa cota com todos da
mesma casa ou empresa. Para atualizador, use o link `/releases/latest/download/ARQUIVO`, que não passa pela
API.

### Boas práticas

1. **Consulta condicional.** Guarde o `ETag` e mande `If-None-Match`. O `304` não gasta a cota: na nossa
   medição, o contador ficou em 75 antes e depois. [medido em 23/12/2026]
2. **Em série**, não em paralelo. Um segundo entre escritas.
3. Em `403` ou `429`, obedeça ao `retry-after`, depois ao `x-ratelimit-reset`; sem nenhum dos dois, espere um
   minuto e vá dobrando. Insistir pode banir a integração.
4. **`404` pode ser falta de permissão**: o GitHub esconde o que você não pode ver.
5. Siga os redirecionamentos e o cabeçalho `Link` da paginação. Peça `per_page=100`.
6. Nunca interprete a saída de `gh` feita para gente. Use `--json` com `--jq`.

[oficial: [REST best practices](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api)]

O GraphQL tem cota própria de 5.000 pontos por hora, até 100 itens por conexão e 10 segundos por consulta.
Algumas ações só existem nele. [oficial: [GraphQL limits](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api)]

## Webhooks

O GitHub faz um `POST` no seu servidor quando algo acontece. Regras de quem recebe:

1. **Confira a assinatura** `X-Hub-Signature-256` sobre o **corpo cru**, em tempo constante, antes de
   interpretar o JSON.
2. **Responda 2xx em até 10 segundos** e processe depois, numa fila.
3. **Não processe duas vezes**: `X-GitHub-Delivery` identifica a entrega, e se repete no reenvio.
4. Confira `X-GitHub-Event` e o campo `action`. Eventos novos aparecem sempre.
5. **O GitHub não reenvia sozinho** o que falhou. Quem não pode perder evento também consulta de tempos em
   tempos.
6. A ordem de chegada não é garantida. Leia o estado atual na API em vez de confiar na sequência.

[oficial: [Webhook best practices](https://docs.github.com/en/enterprise-cloud@latest/webhooks/using-webhooks/best-practices-for-using-webhooks), [Failed deliveries](https://docs.github.com/en/webhooks/using-webhooks/handling-failed-webhook-deliveries), [Validating](https://docs.github.com/en/webhooks/using-webhooks/validating-webhook-deliveries)]

Para testar a conferência da assinatura, a documentação dá um caso pronto: segredo
`It's a Secret to Everybody`, corpo `Hello, World!`, resultado
`757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17`.

**Webhook ou consulta?** Webhook é imediato, mas pede endereço público, assinatura, fila e plano para queda.
Consultar uma vez por minuto custa 60 chamadas por hora de 5.000, não abre porta e se recupera sozinho. Para um
servidor em casa, a consulta ganha.

## GitHub App

É uma identidade própria: permissões finas, instalada só nos repositórios escolhidos, com tokens de 1 hora e
sem depender da conta de ninguém. É o recomendado para integração duradoura.
[oficial: [When to build an App](https://docs.github.com/en/apps/creating-github-apps/about-creating-github-apps/deciding-when-to-build-a-github-app)]

A chave privada do app assina um JWT curto, que é trocado por um token de instalação. Num workflow, a action
oficial faz isso:

```yaml
      - id: app
        uses: actions/create-github-app-token@v3
        with:
          client-id: ${{ vars.APP_CLIENT_ID }}
          private-key: ${{ secrets.APP_PRIVATE_KEY }}
      - run: gh workflow run outro.yml
        env:
          GH_TOKEN: ${{ steps.app.outputs.token }}
          GH_REPO: ${{ github.repository }}
```

Desde 18/12/2026, em prévia, um app pode confiar no próprio workflow por OIDC, **sem chave guardada**. Por
enquanto só para app privado e workflows da **mesma organização**.
[changelog: [18/12/2026](https://blog.github.com/changelog/2026-12-18-github-apps-now-trust-actions-workflows-as-credentials/)]

**Quando vale, num projeto pequeno:** quando um workflow precisa disparar outro pelo que fez, ou ler outro
repositório privado. Para o resto, `GITHUB_TOKEN` e deploy key bastam.

App ou OAuth app: prefira App. O OAuth app dá permissões largas e age sempre como a pessoa.
