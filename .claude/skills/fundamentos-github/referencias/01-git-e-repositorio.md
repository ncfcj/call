# Git e o repositório

O GitHub é um servidor de Git com uma camada de colaboração por cima. Quase toda dúvida sobre tags,
releases e forks se resolve sabendo o que é do Git e o que é do GitHub.

| É do Git (vai no `git clone`) | É do GitHub (fica no site e na API) |
|---|---|
| Commits, branches, tags, arquivos | Pull requests, issues, releases, checks |
| `.github/` e tudo o que está nela | Regras, segredos, ambientes, deployments |
| Autor, data e assinatura do commit | Quem fez o push, permissões, auditoria |

Consequência: clonar o repositório **não** faz backup de issues, releases nem configurações.

## O modelo do Git em seis linhas

1. Um **commit** aponta para uma foto completa dos arquivos e para o commit pai. O nome dele é o hash
   do conteúdo: mudou qualquer coisa, muda o hash. [livro: Pro Git, cap. 10]
2. Uma **branch** é só um nome que aponta para um commit e anda a cada commit novo.
3. Uma **tag** é um nome feito para não andar. O Git deixa mover; a disciplina e as regras do GitHub é
   que impedem.
4. **Tag leve** é só o ponteiro. **Tag anotada** é um objeto com autor, data e mensagem, e pode ser
   assinada. O Pro Git recomenda a anotada para versões. [livro: Pro Git, 2.6]
5. O `git push` não envia tags. Use `git push origin v1.2.3`. O `--follow-tags` envia só as anotadas.
   [livro: Pro Git, 2.6]
6. **Rebase** cria commits novos no lugar dos antigos. Não reescreva o que outra pessoa já pode ter
   usado. [livro: Pro Git, 3.6]

Por isso **SHA completo é identidade** e **nome é indicação**. Quem precisa de garantia (deploy,
action de terceiros, imagem em produção) guarda o SHA ou o digest, não o nome.

## Forks dividem o mesmo depósito

O repositório, os forks e os forks dos forks formam uma rede que compartilha os objetos do Git. Um
commit enviado a qualquer um deles pode ser acessível pelos outros, até depois de o fork ser apagado.
[oficial: [Forks](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/working-with-forks/what-happens-to-forks-when-a-repository-is-deleted-or-changes-visibility)]

Duas consequências práticas:

- Segredo que chegou a um repositório público, ou a um fork, **vazou**. Apagar não desfaz.
- Um SHA que "abre" em `github.com/dono/repo/commit/...` pode ter vindo de um fork. Ao fixar uma action
  por SHA, confira que o commit está numa branch ou tag do repositório original. [oficial: [Secure use](https://docs.github.com/en/actions/reference/security/secure-use)]

## Público ou privado

| Mudança | O que acontece |
|---|---|
| Público → privado | Perde estrelas e observadores. Os forks públicos **continuam públicos**, soltos. No plano Free, o repositório perde recursos (regras, ambientes) e a página do Pages sai do ar |
| Privado → público | Todo o histórico fica visível, **inclusive o histórico e os logs do Actions**. Qualquer um pode fazer fork. As push rulesets são desligadas |

[oficial: [Setting repository visibility](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/managing-repository-settings/setting-repository-visibility)]

Antes de tornar público: procurar segredos em **todo o histórico**, revisar os logs do Actions e trocar
qualquer credencial duvidosa.

**Licença.** Público não quer dizer livre. Sem arquivo de licença vale o direito autoral comum: ninguém
pode copiar, distribuir ou derivar. Os termos do GitHub só permitem ver e fazer fork dentro do site.
[oficial: [Licensing a repository](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository)]

## Renomear e transferir

- O endereço antigo redireciona no site e no `git clone`, `fetch` e `push`.
- **Não** redireciona: chamada a uma *action* hospedada no repositório renomeado, que passa a falhar com
  "repository not found", e o endereço do Pages.
- Nunca crie outro repositório com o nome antigo: isso mata o redirecionamento.

[oficial: [Renaming a repository](https://docs.github.com/en/repositories/creating-and-managing-repositories/renaming-a-repository)]

## Limites do repositório

| Item | Limite | Tipo |
|---|---|---|
| Um arquivo | 100 MB | Bloqueia. O recomendado é até 1 MB |
| Um push | 2 GB | Bloqueia |
| Pasta `.git` | 10 GB | Recomendado |
| Arquivos numa pasta | 3.000 | Recomendado |
| Branches | 5.000 | Recomendado |
| Pushes | 6 por minuto por repositório | Recomendado |
| Rebase and merge | 100 commits | Limite do botão |
| Arquivos num diff | 300 | Limite da tela |

[oficial: [Repository limits](https://docs.github.com/en/repositories/creating-and-managing-repositories/repository-limits)]

Binário gerado não entra no Git: vai para a release, para o registro de pacotes ou para um artefato do
Actions. O histórico guarda cada versão para sempre, e todo clone paga por ela.

## Um segredo entrou num commit

1. **Revogue ou troque a credencial agora.** Depois disso, quase nunca é preciso reescrever o histórico.
2. Descubra onde ela foi usada e confira os acessos no período.
3. Só reescreva se o dado **não pode ser revogado** (dado pessoal, propriedade intelectual). A ferramenta
   é o `git-filter-repo` 2.47 ou mais novo, com `--sensitive-data-removal`.
4. Saiba o custo: mudam todos os hashes dali em diante, caem as assinaturas, PRs perdem diffs e
   comentários, e um clone antigo pode trazer o dado de volta com um push comum.
5. As cópias em cache e nos PRs só saem com o suporte do GitHub, e ele só age quando trocar a credencial
   não resolve.

[oficial: [Removing sensitive data](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/removing-sensitive-data-from-a-repository)]

## Assinatura de commits

O autor de um commit é texto livre: qualquer pessoa pode escrever o seu nome e o seu e-mail. O selo
**Verified** prova que a chave é da conta.

- Dá para assinar com GPG, SSH (o mais simples, pede Git 2.34) ou S/MIME.
- O GitHub guarda a verificação no momento do push: trocar ou revogar a chave depois não derruba o selo.
- **Rebase and merge** pelo botão gera commits **sem** assinatura verificada. Quem exige commits
  assinados deve usar squash, ou fazer o rebase localmente.
- O modo vigilante mostra "Unverified" nos commits sem assinatura feitos em seu nome.

[oficial: [Commit signature verification](https://docs.github.com/en/authentication/managing-commit-signature-verification/about-commit-signature-verification)]

## Arquivos especiais

| Arquivo | Efeito |
|---|---|
| `README.md`, `LICENSE` | Página inicial e licença detectada |
| `.github/workflows/*.yml` | Workflows (skill `fundamentos-devops`) |
| `.github/workflows/actions.lock` | Trava as actions por commit ([08](08-seguranca.md)) |
| `.github/dependabot.yml` | Atualizações automáticas ([08](08-seguranca.md)) |
| `.github/release.yml` | Categorias das notas automáticas ([06](06-releases-e-tags.md)) |
| `.github/CODEOWNERS` | Quem precisa revisar cada caminho ([02](02-pull-requests-e-merge.md)) |
| `.github/pull_request_template.md`, `.github/ISSUE_TEMPLATE/` | Modelos de PR e de issue |
| `SECURITY.md` | Como avisar de uma falha ([08](08-seguranca.md)) |
| `.gitattributes` | Fim de linha, diff e o que entra nos zips da release |
