# O caso do Call

Retrato de 23/12/2026, lido no repositório e na aba Actions. **Confira antes de usar:** quem manda são os arquivos.

## Como uma mudança chega ao usuário

1. PR contra a `main`. Precisa do check `ci-ok`; vale também para administrador. Sem aprovação obrigatória, porque é uma pessoa só.
2. O `ci-ok` resume quatro jobs: `lint`, `test` (com Postgres), `supply-chain` (`cargo-deny`) e `mutation` (só as linhas alteradas).
3. Fora do bloqueio: CodeQL, exe de teste do Windows, APK do Android, controle remoto e tela cheia no Windows.
4. **Servidor:** "Deploy do servidor", por botão. Ele confere que o commit está na `main` e com `ci-ok` verde e cria um deployment. O servidor
   de casa consulta a cada minuto, compila, sobe, confere o `/health` e volta para a imagem anterior se não responder em 60 s.
5. **Desktop:** tag `vX.Y.Z`. O workflow confere a versão e o `CHANGELOG.md`, monta e assina o instalador e publica com o `latest.json`,
   que o aplicativo consulta.

| Arquivo | O quê |
|---|---|
| `.github/workflows/` | As esteiras, com o porquê nos comentários |
| `.github/actions/nexus` | Action composta que dá acesso de leitura ao repositório do Nexus |
| `deploy/wsl/atualizar.sh`, `deploy-github.sh` | Deploy puxado e volta |
| `deploy/runner/LEIA.md` | Runners próprios, só para a `main` |
| `docs/qualidade.md` | Os portões |

## O que já segue as boas práticas

- Deploy **puxado**: nenhuma porta de entrada e nenhuma credencial do servidor no GitHub.
- Deploy só do que passou na CI, sem dois ao mesmo tempo e sem cancelamento no meio.
- Volta automática por imagem quando a versão nova não traz migração (com migração, veja o item 1 abaixo).
- Instalador assinado, com a chave pública dentro do aplicativo.
- Entrada do botão de deploy passada por `env`, sem injeção.
- `permissions` declaradas em todos os workflows, e PRs sempre nos runners do GitHub.
- CI de PR rápida: das 20 últimas verdes, 14 levaram até 3 minutos, 19 até 9 e uma levou 28. [medido, 23/12/2026]

## O que já se sabe que falta

Achados desta pesquisa, por ordem de valor. **Nenhum foi aplicado:** são candidatos à backlog.

**1. A volta automática falha se a versão nova trouxe migração.** Ao subir, a versão anterior encontra no banco uma migração que não conhece, e o
`sqlx` recusa (`VersionMissing`). Reproduzido em 23/12, na pesquisa da skill de arquitetura. [medido] Conserto: aceitar migração desconhecida
(`set_ignore_missing(true)`) e testar a volta com migração. A regra de só fazer mudança compatível continua valendo.

**2. A mutação completa da semana não termina.** As cinco últimas rodadas agendadas falharam ou foram canceladas. [medido] Duas causas
confirmadas:
- O grupo `ci-${{ github.ref }}` é o mesmo para o push na `main` e para o agendamento. Em 21/12, um push cancelou a mutação aos 32
  minutos. Conserto: pôr o evento no grupo.
- Em 07/12 e em 15/12, ela bateu no limite de 90 minutos do job. Conserto: dividir em fatias (`cargo mutants --shard 0/4`, uma por job da
  matriz) ou aumentar o limite.

**3. A release não confere a CI.** O `release.yml` compara a tag com a versão, mas não verifica que o commit está na `main` nem que o `ci-ok`
passou, como o deploy do servidor já faz. Uma tag no commit errado publicaria para todos. Conserto: copiar aquele passo.

**4. Push seguido na `main` cancela a CI do anterior.** O commit do meio fica sem `ci-ok` verde, e o deploy dele é recusado. Só importa
para publicar um commit que não é o último. Conserto junto com o item 2: cancelar só em PR.

**5. Oito dos doze jobs não têm `timeout-minutes`.** Um job travado segura a vez por 6 horas; num runner próprio, por até 5 dias.

**6. Travas pela metade.** Actions de terceiros estão fixadas por SHA; as do GitHub (`actions/*`, `github/codeql-action`) usam a tag móvel. O
`actions.lock` cobriria todas. O `actionlint` (com ShellCheck) passa limpo; o `zizmor` aponta principalmente isto, e serviria como passo do `lint`.

**7. Release com poder demais no mesmo job.** Compila centenas de dependências com `contents: write` e a chave de assinatura no mesmo job.
Separar "construir" de "assinar e publicar" reduz o alcance de uma dependência ruim.

**Segredo que os robôs não têm.** PR do Dependabot precisa do `NEXUS_SSH` também na seção de segredos do Dependabot, senão toda a CI dele
falha.

## Cuidados próprios

- **Chamada ativa:** trocar o servidor derruba as conexões. O aplicativo reconecta, mas publique com a sala vazia.
- **Versões misturadas:** quem está com o app aberto continua na versão antiga. O servidor precisa aceitar a versão anterior.
- **Migração** roda ao subir e não volta. Use expandir e contrair ([Entrega contínua](entrega-continua.md#banco-de-dados)).
- **Uma máquina só** hospeda produção e, se ligados, os runners. O runner Linux está no grupo `docker`: na prática, alcança a produção. Por
  isso só a `main` roda ali.
- O repositório é **público**: log de workflow, artefato e resumo também são. Nada de endereço, nome de máquina ou dado de usuário neles.
- Lógica em script (`scripts/`, `deploy/`), workflow fino. Teste de script de deploy existe: `scripts/teste-deploy-github.sh`.
