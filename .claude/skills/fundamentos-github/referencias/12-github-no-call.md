# O GitHub no Call e no Nexus

Retrato de 23/12/2026, só com o que já é público neste repositório. **Confira nos arquivos antes de decidir**:
o código manda, não este texto. O estado das configurações (Settings) não está aqui; consulte com os comandos
do [11](11-decisoes-e-diagnostico.md).

## O desenho

| Peça | Como é | Arquivo |
|---|---|---|
| Portão de merge | Um check, `ci-ok`, que resume os outros com `if: always()` | `.github/workflows/ci.yml` |
| Release do Windows | Push de tag `vX.Y.Z` igual à versão do `Cargo.toml`; instalador assinado e `latest.json` | `.github/workflows/release.yml` |
| Novidades | Seção da versão no `CHANGELOG.md`, acima da lista automática de PRs | `scripts/notas-da-versao.ps1` |
| Atualizador do Windows | Lê `/releases/latest/download/latest.json` e confere a assinatura com a chave do app | `desktop/src/update.rs` |
| Deploy do servidor | Workflow manual confere o commit e **cria um deployment**; o servidor puxa | `deploy-servidor.yml`, `deploy/wsl/deploy-github.sh` |
| Nexus | Repositório privado, baixado por deploy key de leitura; imagem no ghcr por commit | `.github/actions/nexus/action.yml`, `deploy/wsl/nexus.sh` |
| Runners | PR sempre no GitHub; a `main` pode ir para o servidor de casa, por uma variável | `deploy/runner/LEIA.md` |

## O que está certo e por quê

- **O servidor puxa.** Ninguém entra na rede de casa pelo GitHub, e o token de lá só mexe em deployments.
- **O deploy leva o SHA** e confere duas coisas: o commit está na `main` e o `ci-ok` dele está verde. Por isso
  `required_contexts: []` é seguro ali.
- **O deployment é marcado como visto antes de rodar**, para uma falha não se repetir a cada minuto.
- **PR não chega ao runner de casa**, porque o repositório é público.
- **A assinatura do atualizador é nossa**, separada do GitHub.

## Armadilhas deste projeto

1. **A "latest" é do Windows.** O app do Windows se atualiza por ela. Qualquer outra release, como a do
   Android, precisa de `--latest=false`, e o fluxo deve conferir depois.
2. **Releases imutáveis e uma release móvel não convivem.** Se o Android tiver uma release fixa cujos arquivos
   são trocados a cada versão, ligar a imutabilidade quebra a publicação dele. Resolva o link fixo antes.
3. **`environment: producao` num job criaria um deployment**, e o servidor lê o mais novo daquele ambiente sem
   olhar quem o criou. Para um portão com aprovação, use outro nome de ambiente ou `deployment: false`.
4. **`producao` não é `production`.** O GitHub não o trata como produção sem `production_environment: true`.
5. **PR do Dependabot precisa do `NEXUS_SSH` na lista de segredos do Dependabot.** Sem ele, todos os jobs param
   em "Falta o segredo NEXUS_SSH".
6. **PR vindo de fork não compila**, pelo mesmo motivo: fork não recebe segredo. É o preço de depender de um
   repositório privado.
7. **O Nexus se chamava `conduit`.** O endereço antigo redireciona. Não crie outro repositório com esse nome.
8. **Sessões na nuvem** não enviam tag, não leem segredos nem mudam configurações. Um passo que dependa disso é
   do dono do repositório.
9. **Conta pessoal:** sem fila de merge e sem runner compartilhado entre repositórios.

## Melhorias possíveis, por valor

São sugestões desta pesquisa, **sem decisão tomada**:

1. Regra de tag: `v*` não move nem some. Um minuto, sem efeito no dia a dia.
2. `actions.lock`, a começar pelo `release.yml`, que tem a chave de assinatura.
3. Release por `workflow_dispatch`, com a tag criada no fim: publica pelo navegador ou pelo celular, e um build
   que falha não deixa tag órfã.
4. Chave do atualizador num ambiente `release`, restrito às tags `v*` (ou à `main`, se adotar o item 3).
5. Separar a release em dois jobs: um compila sem segredo, outro assina e publica.
6. Atestado de origem no instalador, já que o repositório é público.
7. Subir o `X-GitHub-Api-Version` do `deploy-github.sh` antes de março de 2028. Ele não usa nada que mudou.
