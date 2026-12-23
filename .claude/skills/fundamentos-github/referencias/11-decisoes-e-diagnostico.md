# Decisões prontas e diagnóstico

## Decisões

| Pergunta | Recomendação | Mudaria se |
|---|---|---|
| Público ou privado? | Público se o código pode ser lido: Actions livre, regras e segurança de graça | Segredo de negócio, ou cliente que exige |
| Conta pessoal ou organização? | Pessoal, trabalhando sozinho | Segunda pessoa, vários repositórios com o mesmo runner, fila de merge |
| Qual merge? | Squash, com o título do PR | Branch de vida longa: merge commit |
| Ruleset ou proteção de branch? | Ruleset | Nada: as duas convivem na migração |
| Quantas aprovações? | 0 sozinho, com CI obrigatório; 1 com mais gente | Área crítica: CODEOWNERS |
| Um repositório ou vários? | Um, se as partes mudam juntas | Público e privado misturados, donos ou ciclos diferentes |
| Tag dispara a release, ou o workflow cria a tag? | O workflow cria, no fim | Costume já estabelecido de dar a tag no terminal |
| Ligar releases imutáveis? | Sim, depois de tirar qualquer release que troca arquivos | Nenhum jeito de tirar a release móvel |
| Lockfile ou SHA à mão? | Lockfile | Ferramenta de análise que ainda exige o SHA |
| Deploy: empurrar ou puxar? | Puxar, em servidor de casa; empurrar com OIDC, em nuvem | Precisa do log inteiro no GitHub |
| PAT, deploy key ou App? | A lista do [04](04-tokens-e-segredos.md) | |
| Webhook ou consulta? | Consulta por minuto, sem porta aberta | Reação em segundos |
| Runner próprio? | Só para repositório privado ou para a `main` | Ver a skill `fundamentos-devops` |

## Sintoma e causa provável

| Sintoma | Causa provável | Como provar |
|---|---|---|
| O workflow criou a tag e a release não saiu | Evento do `GITHUB_TOKEN` não dispara nada | Quem é o autor do push da tag? |
| `Resource not accessible by integration` | Falta uma linha em `permissions:`, ou é PR de fork ou do Dependabot | "GITHUB_TOKEN Permissions" em "Set up job" |
| O checkout falhou depois de mexer em `permissions:` | As não citadas viraram `none` | Falta `contents: read`? |
| PR travado em "Waiting for status to be reported" | O workflow obrigatório foi pulado por filtro, ou o check mudou de nome | Aba Checks, e o nome na regra |
| O PR entrou com job falhando | O check obrigatório foi **pulado** e contou como sucesso | `if: always()` no job resumo? |
| Todo PR do Dependabot falha | Segredo não cadastrado na lista do Dependabot | Settings > Secrets > Dependabot |
| `pull_request_target` parou em dezembro de 2026 | Bloqueio padrão em repositório público | Settings > Actions > Policies > Policy insights |
| O atualizador do app não acha a versão nova | Outra release virou a "latest" | `gh api repos/D/R/releases/latest --jq .tag_name` |
| `gh release upload --clobber` falha | Release imutável | Selo "Immutable" na página |
| Publicar é recusado, embora a tag não exista mais | O nome já foi de uma release imutável | Suba a versão |
| O deployment ficou em `in_progress` | O agente do servidor morreu no meio | Log no servidor |
| Criar deployment devolve 409 | Check pendente, ou conflito do `auto_merge` | Corpo da resposta |
| Criar deployment devolve 202 e nada acontece | `auto_merge` juntou a branch em vez de criar | Mande `auto_merge: false` |
| `denied` ao enviar para o ghcr | Pacote ligado a outro repositório | "Manage Actions access" no pacote |
| O servidor não baixa imagem do ghcr | Token vencido, ou fine-grained | `docker login` de novo, com clássico |
| `Permission denied (publickey)` | Deploy key do repositório errado, ou removida | `ssh -T -i CHAVE git@github.com` |
| `404` num repositório que existe | Token sem acesso | `gh api repos/D/R -i` |
| `403` de vez em quando na API | Limite de uso | Cabeçalhos `x-ratelimit-*` e `retry-after` |
| Tags enviadas, nenhum workflow | Mais de três num push | Envie uma por vez |
| O workflow novo não aparece em "Run workflow" | Ainda não está na branch padrão | Faça o merge antes |
| O agendamento parou | 60 dias sem atividade | Aba Actions, aviso no workflow |

Antes de culpar o seu lado, abra [githubstatus.com](https://www.githubstatus.com).

## Consultas prontas, só de leitura

Troque `D/R` pelo repositório.

```bash
# O que protege a main (as duas camadas)
gh api repos/D/R/rules/branches/main
gh api repos/D/R/branches/main/protection

# O CI está verde neste commit?
gh api "repos/D/R/commits/SHA/check-runs?per_page=100" \
  --jq '.check_runs[] | [.name, .status, .conclusion] | @tsv'

# O último deploy que deu certo
gh api "repos/D/R/deployments?environment=producao&per_page=10" --jq '.[].id' |
  while read -r id; do
    estado=$(gh api "repos/D/R/deployments/$id/statuses?per_page=1" --jq '.[0].state')
    if [ "$estado" = success ]; then
      gh api "repos/D/R/deployments/$id" --jq '[.id, .sha, .created_at] | @tsv'
      break
    fi
  done

# Qual release é a latest, e os digests dos arquivos
gh api repos/D/R/releases/latest --jq '.tag_name, (.assets[] | "\(.name) \(.digest)")'

# Quanto resta da cota
gh api rate_limit --jq .resources.core
```

## Conferência de um repositório

**Conta e acesso**
- [ ] 2FA ligado, códigos de recuperação guardados fora.
- [ ] Colaboradores, deploy keys, webhooks, apps e runners: cada um tem dono e motivo.
- [ ] Nenhum PAT clássico além do que o ghcr exige; todos com validade.

**Regras**
- [ ] Na `main`: PR, check resumo amarrado ao Actions, sem force push, sem exclusão, sem exceção para o dono.
- [ ] Tags de versão não movem nem somem.
- [ ] Só o método de merge usado está ligado. Branch some depois do merge.

**Actions**
- [ ] Token só de leitura por padrão. Escrita declarada no job.
- [ ] Actions travadas por lockfile ou SHA.
- [ ] Segredo de assinatura num ambiente restrito.
- [ ] PR de fora pede aprovação, e nunca chega a runner próprio.

**Segurança**
- [ ] Secret scanning, push protection, Dependabot e code scanning ligados.
- [ ] Aviso privado de falha ligado, com `SECURITY.md`.
- [ ] Licença escolhida de propósito, mesmo que a escolha seja nenhuma.

**Entrega**
- [ ] A release sai do CI, assinada, com "latest" explícito.
- [ ] O deploy leva um SHA, confere a saúde e sabe voltar.
- [ ] A volta para a versão anterior já foi testada.
