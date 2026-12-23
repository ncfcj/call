# Segurança: conta, código e cadeia de suprimentos

O GitHub guarda o código, constrói o binário, tem a chave que o assina e avisa o servidor para publicar.
Quem controla a conta controla tudo isso. A ordem de proteção é: **conta, tokens, regras, workflows,
dependências, código**.

## Ligar em todo repositório público (é de graça)

| Recurso | O que faz | Onde |
|---|---|---|
| 2FA com chave de acesso ou app | Protege a conta. Guarde os códigos de recuperação fora do computador | Conta > Password and authentication |
| **Secret scanning** e **push protection** | Acha segredo no histórico e **barra o push** com segredo | Settings > Advanced Security |
| **Dependabot alerts** e **security updates** | Avisa de dependência vulnerável e abre o PR | Settings > Advanced Security |
| **Code scanning** (CodeQL) | Procura falhas no código **e nos workflows** (linguagem `actions`) | Settings > Advanced Security, ou workflow |
| **Private vulnerability reporting** | Quem acha uma falha avisa em particular, não numa issue pública | Settings > Advanced Security |
| `SECURITY.md` | Diz como avisar e quais versões recebem correção | Raiz ou `.github/` |
| Ruleset de branch e de tag | [03](03-permissoes-e-regras.md) | Settings > Rules |
| Releases imutáveis | [06](06-releases-e-tags.md) | Settings > General |

[oficial: [Security features](https://docs.github.com/en/code-security/getting-started/github-security-features), [Quickstart](https://docs.github.com/en/code-security/getting-started/quickstart-for-securing-your-repository)]

A documentação diz que o secret scanning roda sozinho em repositório público, mas **confira**: a tela e a API
podem mostrar o recurso desligado.

```bash
gh api repos/DONO/REPO --jq .security_and_analysis    # só o administrador vê
gh api repos/DONO/REPO/private-vulnerability-reporting
```

Em repositório **privado**, secret scanning, push protection e code scanning são produtos pagos e pedem Team
ou Enterprise. Os alertas do Dependabot continuam grátis.

A proteção de push da sua **conta** já vem ligada e barra segredo indo para qualquer repositório público, mas
ela não cobre outras pessoas. [oficial: [Push protection](https://docs.github.com/api/article/body?pathname=%2Fen%2Fcode-security%2Fconcepts%2Fsecret-security%2Fpush-protection)]

## A cadeia: uma action é código de estranho com os seus segredos

Dois ataques reais, o mesmo truque: **mover a tag**.

- **tj-actions/changed-files, março de 2025** (CVE-2025-30066). As tags passaram a apontar para um commit que
  lia a memória do runner e escrevia os segredos no log. Mais de 23.000 repositórios usavam a action.
  [incidente: [GHSA-mrrh-fwg8-r2c3](https://github.com/advisories/ghsa-mrrh-fwg8-r2c3)]
- **trivy-action, março de 2026**. 76 das 77 tags foram trocadas. Era uma ferramenta de segurança, e a entrada
  foi uma credencial que não tinha sido trocada por completo depois de um ataque anterior.
  [incidente: [GHSA-69fq-xp46-6x23](https://github.com/aquasecurity/trivy/security/advisories/GHSA-69fq-xp46-6x23)]

### Travar as actions: lockfile primeiro, SHA depois

Desde outubro de 2026 existe o **lockfile de workflows**, em todos os planos. O workflow continua legível
(`@v7.0.1`), e o `.github/workflows/actions.lock` guarda o commit de cada action e **das actions que ela
usa**, coisa que fixar o SHA à mão não cobre. A documentação o trata como a proteção mais forte.
[changelog: [28/10/2026](https://blog.github.com/changelog/2026-10-28-github-actions-workflow-lockfiles-are-generally-available/); oficial: [Lockfiles](https://docs.github.com/en/actions/concepts/security/workflow-dependency-lockfiles), [Secure use](https://docs.github.com/en/actions/reference/security/secure-use)]

```bash
gh extension install github/gh-actions-lock
gh actions-lock .github/workflows/release.yml   # um workflow; sem argumento, todos
gh actions-lock --verify                        # no CI: falha se o lockfile está velho
```

- Comece pelo workflow que tem segredos. Dá para adotar um por vez.
- A ferramenta **reescreve os `uses:`**: troca `@v3` pela versão exata e `./caminho` por `$/caminho`. Leia o
  diff.
- Não cobre workflow reutilizável de outro repositório: esse se fixa por SHA completo.
- O Dependabot atualiza o lockfile no mesmo PR.
- Mudou `commit` no lockfile: revise como dependência. Mudou `owner_id` ou `repo_id`: **pare**, o nome aponta
  para outro repositório.
- Depois de adotar, a política "Require lockfile" impede voltar atrás.

[oficial: [Lock dependencies](https://docs.github.com/en/enterprise-cloud@latest/actions/how-tos/secure-your-work/lock-workflow-dependencies), [Enforce](https://docs.github.com/en/actions/how-tos/administer/enforce-workflow-lockfiles)]

Sem lockfile, fixe o SHA completo com a versão no comentário: `uses: dono/action@<40 caracteres> # v2.1.0`. O
Dependabot atualiza os dois, mas **não gera alerta de vulnerabilidade** para action fixada por SHA.

Lockfile e SHA garantem que o código **não mudou**. Não garantem que ele é bom. Menos actions é melhor: três
linhas de shell com `gh` substituem muitas.

### Regras de workflow

A teoria e os exemplos estão na skill `fundamentos-devops` (`referencias/actions-seguranca.md`). O mínimo:

- `permissions: contents: read` no topo, e escrita só no job que precisa.
- `pull_request_target` só sem baixar nem rodar código do PR. O melhor é não usar.
- Texto de fora (título de PR, nome de branch) entra por `env:`, nunca direto no `run:`.
- **Runner próprio e repositório público não combinam.** Se precisar, só a branch principal vai para ele, e PR
  de fora exige aprovação. [oficial: [Secure use](https://docs.github.com/en/actions/reference/security/secure-use)]
- O job que compila não tem segredo de publicação.

## Dependabot

São três coisas com um nome só:

| | O que é | Precisa de `dependabot.yml`? |
|---|---|---|
| **Alerts** | Aviso de vulnerabilidade | Não |
| **Security updates** | PR que corrige a vulnerabilidade | Não |
| **Version updates** | PR de versão nova, com ou sem falha | Sim |

- Desde julho de 2026 há **espera padrão de 3 dias** para versão nova (`cooldown`). Ela protege: pacote malicioso costuma ser
  descoberto em horas ou dias. Não vale para correção de segurança.
- `groups` junta atualizações num PR. Agrupe correções e menores; deixe as maiores separadas.
- Até 5 PRs de versão abertos por ecossistema (`open-pull-requests-limit`), e até 10 de segurança.
- Ecossistemas úteis aqui: `cargo`, `github-actions`, `gradle`, `docker`, `docker-compose`, `rust-toolchain`.
- PR dele não recebe os segredos do Actions ([04](04-tokens-e-segredos.md)).

[changelog: [14/07/2026](https://blog.github.com/changelog/2026-07-14-dependabot-version-updates-introduce-default-package-cooldown/); oficial: [Dependabot options](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference), [Ecosystems](https://docs.github.com/en/code-security/reference/supply-chain-security/supported-ecosystems-and-repositories)]

## Provar de onde veio um binário

| Mecanismo | Prova | Quem confere |
|---|---|---|
| Digest SHA-256 | O arquivo não corrompeu | Qualquer um, se confia na página |
| Release imutável | Não mudou depois de publicado | `gh release verify-asset` |
| **Atestado de origem** | Saiu deste repositório, deste workflow e deste commit | `gh attestation verify ARQUIVO -R DONO/REPO` |
| Assinatura própria | Foi feito por quem tem a chave | O próprio app, sem internet |
| Assinatura de código do Windows | Identidade do editor | O Windows |

Eles se somam. O atestado usa `actions/attest`, chega ao nível 2 do SLSA, e ao 3 com o build num workflow
reutilizável isolado. No Free, só em repositório público. Um atestado que **ninguém confere** não protege.
[oficial: [Attestations](https://docs.github.com/en/actions/concepts/security/artifact-attestations), [How to](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations/using-artifact-attestations-to-establish-provenance-for-builds)]

## Resposta a incidente

**Uma action ou dependência foi comprometida**

1. **Conter:** bloqueie a action em Settings > Actions, ou desligue o Actions.
2. **Achar:** quais execuções rodaram a versão ruim na janela do ataque. Compare o **SHA que rodou**, no log de
   "Set up job", com os do aviso. A busca de código só vê a branch padrão.
3. **Trocar** todos os segredos que essas execuções podiam ler, a partir de um computador limpo. Troque
   **todos de uma vez**: troca pela metade foi a porta do segundo ataque ao Trivy.
4. **Procurar o que ficou:** workflow novo, branch, deploy key, webhook, runner ou colaborador que você não
   criou.
5. **Avisar** quem baixou algo feito na janela, com uma versão nova e um aviso de segurança.

[oficial: [Supply chain compromise](https://docs.github.com/en/enterprise-cloud@latest/code-security/tutorials/secure-your-organization/supply-chain-compromise)]

**A conta foi invadida:** troque a senha e o 2FA, encerre as sessões, revogue tokens, chaves SSH e apps, e siga
do passo 4.

**Alguém relatou uma falha:** responda em particular, corrija no espaço privado do *security advisory*, lance a
versão e só então publique o aviso.

## Medir a postura

O [OpenSSF Scorecard](https://github.com/ossf/scorecard/blob/main/docs/checks.md) dá nota a um repositório
público. Risco crítico: workflow perigoso e webhook sem segredo. Alto: proteção de branch, permissões do
token, releases assinadas, revisão, vulnerabilidades. Use como lista de conferência, não como meta: um projeto
de uma pessoa nunca pontua em "revisão" e "colaboradores". [estudo]
