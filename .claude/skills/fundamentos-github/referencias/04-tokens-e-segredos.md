# Tokens, chaves e segredos

## Qual credencial usar

Desça a lista e pare na primeira que resolve:

1. **Pessoa no terminal:** `gh auth login`. Nada de token colado em arquivo.
2. **Workflow no próprio repositório:** `GITHUB_TOKEN`, com o mínimo em `permissions:`.
3. **Workflow em nuvem de terceiros:** OIDC, sem segredo guardado (skill `fundamentos-devops`).
4. **Servidor que só lê um repositório privado:** deploy key só de leitura.
5. **Servidor que fala com a API:** GitHub App ou, em projeto pequeno, token fine-grained de um só
   repositório, com uma só permissão e validade.
6. **Ler o registro de pacotes de fora do Actions:** token clássico com `read:packages`, porque os
   fine-grained ainda não acessam o Packages.
7. **Automação de longo prazo, em vários repositórios:** GitHub App.

## Comparação

| Credencial | Prefixo | Dura | Presa a | Observação |
|---|---|---|---|---|
| `GITHUB_TOKEN` | `ghs_` | O job (até 6 h; 24 h em runner próprio) | Uma execução | Só alcança o próprio repositório |
| Token de instalação de App | `ghs_` | 1 hora | Instalação do app | Limite de API próprio; não depende de uma pessoa |
| Token de usuário de App | `ghu_` | 8 horas | Pessoa | Renovado com `ghr_`, que dura 6 meses |
| Fine-grained PAT | `github_pat_` | Você escolhe, com opção de não expirar | Pessoa e um dono | Até 50 por conta |
| PAT clássico | `ghp_` | Até revogar ou expirar | Pessoa, **tudo** o que ela acessa | Evite |
| OAuth app | `gho_` | Até revogar | Pessoa | É o do `gh auth login`, que passou a expirar (abaixo) |
| Deploy key | (SSH) | **Nunca expira** | Um repositório | Continua valendo se quem criou sair do projeto |
| Chave SSH da conta | (SSH) | Nunca expira | Pessoa, tudo | Não coloque em servidor |

[oficial: [Credential types](https://docs.github.com/en/organizations/managing-programmatic-access-to-your-organization/github-credential-types), [GITHUB_TOKEN](https://docs.github.com/en/actions/concepts/security/github_token)]

- Token sem uso por um ano é removido pelo GitHub. Apagar o token usado para criar uma deploy key **apaga
  a chave junto**. [oficial: [Managing PATs](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens)]
- O fine-grained não acessa Packages, nem a API de Checks, nem repositório em que você é colaborador externo.
- Desde o `gh` 2.108 (dezembro de 2026), o login novo usa token curto, renovado sozinho. Script não deve
  guardar a saída de `gh auth token`: chame na hora. [changelog: [16/12/2026](https://blog.github.com/changelog/2026-12-16-github-cli-expiring-tokens-by-default-for-new-logins-ga/)]

## Deploy key

Uma chave SSH ligada a **um** repositório, só de leitura por padrão. Serve para o servidor ou o CI baixar
código privado. [oficial: [Deploy keys](https://docs.github.com/en/authentication/connecting-to-github-with-ssh/managing-deploy-keys)]

- A mesma chave não pode ser usada em dois repositórios. Vários repositórios pedem um par para cada, com um
  `Host` por chave no `~/.ssh/config`.
- Com escrita, vale quase tanto quanto um colaborador. Não ligue sem precisar.
- Fixe a chave do servidor do GitHub no `known_hosts`. Não use `StrictHostKeyChecking=no`.

## GITHUB_TOKEN: três fatos que surpreendem

**1. O que ele faz não dispara outros workflows.** Push, tag, release ou merge feitos com o `GITHUB_TOKEN`
não iniciam nada, para evitar laço infinito. As exceções são `workflow_dispatch` e `repository_dispatch`.
Um PR aberto por ele gera execuções que esperam aprovação.
[oficial: [GITHUB_TOKEN](https://docs.github.com/en/actions/concepts/security/github_token)]

É a causa mais comum de "criei a tag no workflow e a release não saiu". Saídas, da melhor para a pior:
fazer tudo no mesmo workflow; chamar o outro com `gh workflow run`; usar um GitHub App.

**2. Declarou uma permissão, as outras viram `none`.** Quem escreve só `packages: write` perde o
`contents: read` e o checkout falha em repositório privado.
[oficial: [Workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax)]

**3. Ele não pode mexer em `.github/workflows/`.** Criar uma release cuja referência altera workflows **em
relação à branch padrão** também falha, com 403 ou 404. Publicar a partir da própria `main` não tem esse
problema. [oficial: [Releases API](https://docs.github.com/en/rest/releases/releases)]

| Tarefa | `permissions:` |
|---|---|
| Ler código | `contents: read` |
| Criar release ou tag | `contents: write` |
| Criar deployment e status | `deployments: write` |
| Ler checks de um commit | `checks: read` |
| Publicar no ghcr | `packages: write` |
| Atestar um binário | `id-token: write`, `attestations: write`, `contents: read` |
| Enviar resultado de análise | `security-events: write` |
| Comentar em PR | `pull-requests: write` |

## Segredos

| Onde | Quem lê | Observação |
|---|---|---|
| Repositório | Qualquer workflow do repositório | Até 100 |
| Ambiente | Só jobs que declaram o ambiente, depois das proteções dele | Até 100 |
| Organização | Repositórios escolhidos | Até 1.000 |
| **Dependabot** | Workflows iniciados pelo Dependabot | Lista **separada** |

Nome repetido: o ambiente vence o repositório, que vence a organização. Cada segredo tem até 48 KB.
[oficial: [Secrets reference](https://docs.github.com/en/actions/reference/security/secrets)]

- **PR do Dependabot não recebe os segredos do Actions** e roda com token só de leitura, como se viesse de
  um fork. Se o build precisa de um segredo, cadastre-o também em Settings > Secrets and variables >
  Dependabot. Repetir a execução à mão não muda isso.
  [oficial: [Dependabot on Actions](https://docs.github.com/en/code-security/reference/supply-chain-security/troubleshoot-dependabot/dependabot-on-actions)]
- PR de fork não recebe segredo nenhum. É proteção, não defeito.
- A máscara do log só esconde o texto exato. Base64, JSON ou um pedaço do segredo passam. Guarde cada valor
  separado, e registre valor derivado com `::add-mask::`.
- Passe segredo por `env:`, nunca como argumento: a linha de comando aparece para outros processos.
- **`vars` não é segredo.** Serve para configuração, e aparece no log.
- **Num runner próprio, segredo de ambiente não fica isolado** dos outros jobs da máquina.
  [oficial: [Deployments and environments](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments)]

**Quem tem escrita lê os segredos do repositório**, porque pode criar um workflow que os envie para fora.
Segredo que só a release usa deve ficar num **ambiente** restrito à tag ou à `main`.

## Trocar uma credencial sem parar nada

1. Crie a nova. 2. Cadastre onde é usada. 3. Prove que funciona, com uma execução real. 4. Revogue a
velha. 5. Confira que nada quebrou. Num vazamento, a ordem muda: **revogue primeiro**.

A exceção é **chave de assinatura** de app ou de atualização: quem já instalou confia só na antiga. Trocar
sem uma versão de transição assinada pela antiga corta as atualizações de todo mundo. Guarde cópia fora do
GitHub, porque **segredo gravado não pode ser lido de volta**.
