# O caso do Call

Retrato de 23/12/2026, lido no repositório e na aba Actions. **Confira antes de usar:** quem manda são os arquivos.

## Como uma mudança chega ao usuário

1. PR contra a `main`. Precisa do check `ci-ok`; vale também para administrador. Sem aprovação obrigatória, porque é uma pessoa só.
2. O `ci-ok` resume quatro jobs: `lint`, `test` (com Postgres), `supply-chain` (`cargo-deny`) e `mutation` (só as linhas alteradas).
3. Fora do bloqueio: CodeQL, exe de teste do Windows, APK do Android, controle remoto e tela cheia no Windows.
4. **Servidor:** "Deploy do servidor", por botão. Ele confere que o commit está na `main` e com `ci-ok` verde e cria um deployment. O servidor
   de casa consulta a cada minuto, compila, sobe, confere o `/health` e volta para a imagem anterior se não responder em 60 s.
5. **Desktop:** workflow manual na `main`. Ele confere a versão, o `CHANGELOG.md` e o `ci-ok`, monta e assina o instalador e publica com a tag `vX.Y.Z` e o `latest.json`,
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
- Volta automática por imagem, também quando a versão nova trouxe migração (item 1 abaixo).
- Instalador assinado, com a chave pública dentro do aplicativo.
- Entrada do botão de deploy passada por `env`, sem injeção.
- `permissions` declaradas em todos os workflows, e PRs sempre nos runners do GitHub.
- CI de PR rápida: das 20 últimas verdes, 14 levaram até 3 minutos, 19 até 9 e uma levou 28. [medido, 23/12/2026]

## O que já se sabe que falta

Achados desta pesquisa, por ordem de valor. Os sem nota de correção são candidatos à backlog; os outros
corrigidos estão no fim da seção.

**1. A volta automática falhava se a versão nova trouxesse migração. Corrigido em 23/12/2026:** o `server` aceita subir num banco com
migrações que não conhece (`server/src/migrations.rs`). A volta depende de a versão **anterior** já ter a correção, e a regra de só fazer
mudança compatível continua valendo.

**2. Sete dos treze jobs não têm `timeout-minutes`.** Um job travado segura a vez por 6 horas; num runner próprio, por até 5 dias.

**3. Travas pela metade.** Actions de terceiros estão fixadas por SHA; as do GitHub (`actions/*`, `github/codeql-action`) usam a tag móvel. O
`actions.lock` cobriria todas. O `actionlint` (com ShellCheck) passa limpo; o `zizmor` aponta principalmente isto, e serviria como passo do `lint`.

**4. Release com poder demais no mesmo job.** Compila centenas de dependências com `contents: write` e a chave de assinatura no mesmo job.
Separar "construir" de "assinar e publicar" reduz o alcance de uma dependência ruim.

**Corrigidos em 23/12/2026**, e o que ensinam:
- **A mutação completa da semana não terminava.** Passou pela última vez em 23/11, com 725 mutantes. Em 07/12 e 15/12, com mais de 1.700,
  bateu nos 90 minutos do job; em 21/12, um push na `main` a cancelou, porque os dois usavam o mesmo grupo de `concurrency`. [medido] Agora
  tem workflow próprio (`mutacao-completa.yml`), em fatias. Em 28/12, com 3.843 mutantes, as quatro bateram de novo nos 90 minutos, e viraram oito. Trabalho agendado que cresce com o código precisa de folga e de dono.
- **A release não conferia o commit.** Agora o `release.yml` exige que ele esteja na `main` e com o `ci-ok` verde
  (`scripts/confere-commit.sh`), e espera a CI se ela ainda estiver rodando.
- **Push seguido na `main` cancelava a CI do anterior**, e o commit do meio ficava sem `ci-ok`. Agora só PR cancela.

**Segredo que os robôs não têm.** PR do Dependabot precisa do `NEXUS_SSH` também na seção de segredos do Dependabot, senão toda a CI dele
falha.

## Cuidados próprios

- **Chamada ativa:** trocar o `server` não tira da chamada quem tem o app 0.29.0 ou mais novo. Trocar o **Nexus** tira todos por alguns
  segundos, porque a mídia passa por ele: publique com a sala vazia.
- **Versões misturadas:** quem está com o app aberto continua na versão antiga. O servidor precisa aceitar a versão anterior.
- **Migração** roda ao subir e não volta. Use expandir e contrair ([Entrega contínua](entrega-continua.md#banco-de-dados)).
- **Uma máquina só** hospeda produção e, se ligados, os runners. O runner Linux está no grupo `docker`: na prática, alcança a produção. Por
  isso só a `main` roda ali.
- O repositório é **público**: log de workflow, artefato e resumo também são. Nada de endereço, nome de máquina ou dado de usuário neles.
- Lógica em script (`scripts/`, `deploy/`), workflow fino. Teste de script de deploy existe: `scripts/teste-deploy-github.sh`.
