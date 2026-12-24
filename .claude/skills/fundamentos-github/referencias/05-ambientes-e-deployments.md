# Ambientes e deployments

Três coisas diferentes com nomes parecidos:

| | O que é |
|---|---|
| **Ambiente** (*environment*) | Um destino com nome, que guarda proteções, segredos e variáveis |
| **Deployment** | O pedido e o registro: "publique este commit neste ambiente" |
| **Status do deployment** | O andamento: `queued`, `in_progress`, `success`, `failure`... |

Release não é deployment. **Release** é a versão entregue a quem usa. **Deployment** é o que está rodando num
lugar. Um app instalado tem release; um servidor tem deployment.

## O GitHub não entra no seu servidor

O GitHub registra o pedido e avisa. Quem publica é outra peça. A própria documentação lembra que ele nunca
acessa os seus servidores. [oficial: [Deployments](https://docs.github.com/en/rest/deployments/deployments)] Há três desenhos:

| Desenho | Como | A favor | Contra |
|---|---|---|---|
| **Empurrar** | O job do Actions entra no servidor (SSH, API da nuvem) | Simples, log no GitHub | Precisa de porta aberta e de chave de produção no GitHub |
| **Runner próprio** | O job roda na máquina de destino | Sem porta aberta | Código do repositório roda no servidor. Perigoso em repositório público |
| **Puxar** | O servidor pergunta por deployments novos e publica | Sem porta aberta, sem chave no GitHub; o token do servidor só mexe em deployments | O log fica no servidor; é preciso escrever o agente |

Para servidor em casa ou atrás de NAT, **puxar** é o melhor. É o desenho do Call ([12](12-github-no-call.md)).

## Criar um deployment pela API

```bash
jq -n --arg sha "$SHA" '{
  ref: $sha, environment: "producao", production_environment: true,
  auto_merge: false, required_contexts: [], description: "Pedido pelo workflow"
}' | gh api "repos/$GITHUB_REPOSITORY/deployments" --input - --jq .id
```

| Campo | Padrão | Por que mudar |
|---|---|---|
| `ref` | (obrigatório) | Use o **SHA**. Branch anda entre o pedido e a publicação |
| `auto_merge` | `true` | Com `true`, o GitHub pode **juntar a branch padrão na sua** e devolver 202 **sem criar** o deployment. Use `false` |
| `required_contexts` | todos os checks | `[]` pula a conferência. Só faça isso se conferiu o CI antes |
| `production_environment` | `true` só se o nome for exatamente `production` | Um ambiente chamado `producao` fica como não produção, se você não disser |
| `transient_environment` | `false` | `true` para ambiente de PR, que some depois |

201 é criado; 202 é "fiz merge, tente de novo"; 409 é conflito ou check que não passou.
[oficial: [Deployments API](https://docs.github.com/en/rest/deployments/deployments)]

## Contar o andamento

```bash
gh api "repos/DONO/REPO/deployments/$ID/statuses" \
  -f state=success -f description="No ar: $CURTO" -f environment_url=https://exemplo.com
```

- `description` aceita 140 caracteres. `log_url` leva ao log; `environment_url` vira o botão de abrir.
- Pela documentação, um `success` marca como `inactive` os deployments anteriores do mesmo ambiente, **se ele
  não for de produção**. `auto_inactive: false` evita.
  [oficial: [Deployment statuses](https://docs.github.com/en/rest/deployments/statuses)]
- **Não descubra o que está no ar pelo `inactive`.** Nos 8 deployments mais recentes do Call, todos de não
  produção, nenhum `inactive` apareceu na API. [medido em 23/12/2026] Use "o mais novo com `success`" e,
  melhor ainda, pergunte ao próprio servidor qual versão ele roda.
- Um status `inactive` não inicia workflow. [oficial: [Events](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows)]
- Só dá para apagar deployment inativo, a menos que seja o único.

## Proteções do ambiente

| Proteção | O que faz |
|---|---|
| **Revisores obrigatórios** | Até 6 pessoas ou times; uma aprovação basta. Dá para proibir aprovar o próprio pedido |
| **Espera** | De 1 minuto a 30 dias, sem cobrar minutos |
| **Branches e tags permitidas** | Só a `main`, ou só tags `v*`, usam o ambiente |
| **Regras de apps** | Um serviço externo aprova ou barra. Em prévia |

Administrador fura as regras por padrão; dá para desligar.

**Planos.** Em repositório **público**, tudo funciona no Free. Em **privado**: segredos do ambiente e
restrição de branch pedem Pro ou Team; revisores e espera pedem Enterprise.
[oficial: [Deployments and environments](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments)]

Detalhes que pegam:

- As proteções valem para **jobs que declaram** `environment:`. Um deployment criado direto pela API não
  passa por elas.
- Um workflow que cita um ambiente inexistente **cria** o ambiente, sem proteção. Erro de digitação vira
  ambiente novo e aberto. [oficial: [Managing environments](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments)]
- Um job com `environment:` **cria um deployment sozinho**. Se um servidor puxa deployments daquele
  ambiente, ele publicaria também esse. Use outro nome para o portão (`aprovacao`), ou `deployment: false`,
  que usa segredos e variáveis sem criar o registro.
  [oficial: [Workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax)]
- Tornar o repositório privado no Free faz as proteções e os segredos do ambiente serem **ignorados**.

## Um deploy confiável

1. **Conferir**: o commit está na `main` e o check resumo está verde **naquele SHA**.
2. **Construir uma vez** e publicar com nome que não muda (imagem com o SHA, ou digest).
3. **Pedir** o deployment com o SHA.
4. **Um por vez**: `concurrency` no workflow com `cancel-in-progress: false`, e trava no servidor.
5. **Marcar como visto antes de executar**, para um deploy que derruba o agente não se repetir sem fim.
6. **Verificar a saúde** depois de trocar, não só se o processo subiu.
7. **Voltar sozinho** para a versão anterior se a verificação falhar.
8. **Relatar** `success` ou `failure`. Um deployment parado em `in_progress` significa que o agente morreu.
9. **Migração de banco compatível com a versão anterior**, ou o passo 7 não funciona.

Voltar atrás é publicar de novo o SHA anterior, pelo mesmo caminho. Não existe "desfazer" no GitHub.
