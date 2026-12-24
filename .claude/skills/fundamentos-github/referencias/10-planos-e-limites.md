# Planos, preços e limites

**Este capítulo envelhece primeiro.** Conferido em 23/12/2026. Antes de decidir com dinheiro, abra a página
citada.

## O que muda entre público e privado, por plano

| Recurso | Público (Free) | Privado (Free) | Privado (Pro) | Privado (Team) |
|---|---|---|---|---|
| Rulesets e proteção de branch | Sim | **Não** | Sim | Sim |
| CODEOWNERS com aprovação exigida | Sim | Não | Sim | Sim |
| Auto-merge | Sim | Não | Sim | Sim |
| Políticas do Actions | Sim | Não | Não | Sim |
| Segredos de ambiente | Sim | Não | Sim | Sim |
| Revisores e espera no ambiente | Sim | Não | Não | Não (só Enterprise) |
| Secret scanning e code scanning | Sim | Não | Não | Pago à parte |
| Alertas do Dependabot | Sim | Sim | Sim | Sim |
| Atestado de origem | Sim | Não | Não | Não (só Enterprise) |
| Lockfile de workflows | Sim | Sim | Sim | Sim |
| Fila de merge | Só de organização | Não | Não | Não (só Enterprise) |
| Minutos do Actions, máquina padrão | **Livres** | Cota | Cota | Cota |

Fontes: [plans](https://docs.github.com/en/get-started/learning-about-github/githubs-plans),
[security features](https://docs.github.com/en/code-security/getting-started/github-security-features) e a
página de cada recurso nos capítulos anteriores. A documentação não traz a coluna do Pro para as políticas do
Actions: ela diz "público, e privado no Team ou Enterprise".

## Actions

A página de cobrança passou a mostrar a cota em **dinheiro**, não em minutos. A página de planos ainda fala em
minutos. As duas batem: US$ 12 a US$ 0,006 são 2.000 minutos de Linux.

| Plano | Incluído por mês | Artefatos | Cache |
|---|---|---|---|
| Free | US$ 12 | 500 MB | 10 GB por repositório |
| Pro | US$ 18 | 1 GB | 10 GB |
| Team | US$ 18 | 2 GB | 10 GB |

| Máquina | Por minuto | Minutos com US$ 12 |
|---|---|---|
| Linux, 2 núcleos | US$ 0,006 | 2.000 |
| Linux arm64 | US$ 0,005 | 2.400 |
| Windows | US$ 0,010 | 1.200 |
| macOS | US$ 0,062 | ~190 |

[oficial: [Actions billing](https://docs.github.com/billing/managing-billing-for-github-actions/about-billing-for-github-actions); os minutos são conta nossa]

- **Runner próprio continua grátis.** A cobrança de US$ 0,002 por minuto, anunciada para março de 2026, foi
  **adiada sem data nova**, não cancelada.
  [oficial: [Pricing changes](https://github.com/resources/insights/2026-pricing-changes-for-github-actions)]
- Em repositório público, a máquina **maior** é cobrada.
- Artefato esquecido ocupa a cota por 90 dias. Diga `retention-days`.

## Outros números

| Item | Limite |
|---|---|
| Job em máquina do GitHub | 6 horas |
| Token do job em runner próprio | 24 horas |
| Arquivo de release | Menos de 2 GiB, até 1.000 por release |
| Segredos por repositório / por ambiente | 100 / 100, de 48 KB |
| Entradas do `workflow_dispatch` | 25 |
| `schedule` | Mínimo de 5 minutos, em UTC se não disser `timezone` |
| Rulesets por repositório | 75 |
| Tags num push, para gerar evento | Até 3 |
| ghcr | Grátis, camada de até 10 GB |

**Agendamento não é relógio.** Atrasa em hora cheia e pode ser descartado. Em repositório público, é desligado
depois de 60 dias sem atividade. Fuja do minuto 0 e não ponha backup crítico nele.
[oficial: [Events](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows)]

## E se o GitHub cair

O site fora do ar não pode derrubar o produto:

- O servidor em produção não depende do GitHub para **funcionar**, só para **atualizar**.
- O app tolera falha na busca de atualização, sem travar a abertura.
- Existe um jeito escrito e testado de publicar no servidor sem o Actions.
- Há um clone recente fora do GitHub, e cópia das chaves de assinatura. Um `git clone --mirror` guarda o Git;
  issues, releases e segredos ficam de fora.
