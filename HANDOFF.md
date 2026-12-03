# Handoff — Call (02/12/2026)

Arquivo de passagem entre sessões. Não commitar.

## Contexto rápido

- MVP de chat de texto e voz estilo Discord, monorepo Rust. Leia `CLAUDE.md`, `README.md` e
  `Plano de MVP.md`. Responder em português.
- Produto: app desktop nativo Windows (`desktop/`, iced 0.14 + SDK Rust do LiveKit 0.12.1).
  Web (Leptos) congelada. Servidor axum no Render; voz no LiveKit Cloud.
- O SDK do LiveKit tem um patch local em `vendor/` (volume por faixa remota); veja `vendor/README.md`.
- Busca no código: sempre CodeGraph (`codegraph_explore`); o hook bloqueia grep/rg/find em código.

## Fluxo combinado

- Uma issue = um branch a partir de `main` = um PR, que sobe a versão do workspace
  (`Cargo.toml` `[workspace.package]`) e o `Cargo.lock`.
- Cada PR tem um script de teste em `scripts/` (com BOM UTF-8), citado na frase "Testes do app"
  do `README.md`, e um `## Comments` na issue (`.scratch/<feature>/issues/`), que vai para
  `Status: ready-for-human`. Scripts com BOM UTF-8 e fim de linha LF.
- Cada PR que sobe a versão acrescenta a sua seção no `CHANGELOG.md` (no máximo 5 itens).
- O usuário valida e faz o merge. Tag `vX.Y.Z` só quando ele pedir; a tag dispara o
  `release.yml`, que publica a release e os apps instalados se atualizam sozinhos.
- **Versionamento semântico (regra do usuário, 01/12):** antes de criar uma tag, e já ao subir a
  versão no PR, classificar as mudanças desde a última tag. A classe mais alta decide:
  - **MAJOR:** algo incompatível. O app antigo para de funcionar com o servidor novo, uma
    migração apaga ou reescreve dados, ou uma funcionalidade é removida. Em 0.x, levar ao
    usuário antes de ir para 1.0.0.
  - **MINOR:** uma funcionalidade nova e compatível.
  - **PATCH:** só correções, desempenho, texto, dependências e mudanças internas.
  
  Dizer a classe e o motivo ao propor a tag. Se o `Cargo.toml` não bater, corrigir num PR antes,
  renomeando a seção do `CHANGELOG.md`.
- Commits: `git -c user.email=187470869+ncfcj@users.noreply.github.com commit ...`, terminando com
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. PRs terminam com
  `🤖 Generated with [Claude Code](https://claude.com/claude-code)`.
- `gh` sempre com `GH_TOKEN=$(gh auth token --user ncfcj)`; não trocar a conta ativa do gh.
- Builds: `CARGO_TARGET_DIR=~/.cargo-target/claude`; antes de commitar,
  `cargo fmt -p call-desktop`, `cargo clippy -p call-desktop --all-targets -- -D warnings` e
  `cargo test -p call-desktop`; o web congelado precisa compilar:
  `cargo clippy -p web --target wasm32-unknown-unknown -- -D warnings`. Os `sqlx::test` só rodam
  no CI (não há Postgres de teste local).
- Para testar a API à mão sem mexer no servidor do usuário: `BIND_ADDR=127.0.0.1:3001` e parar
  depois. O servidor roda as migrations ao subir, então o banco de dev fica com as migrations do
  branch, e um binário de branch mais antigo pode recusar subir nele.
- Edições grandes em `desktop/src/chat.rs`: scripts Python no scratchpad, com `assert` de
  ocorrência única antes de cada troca.

## Estado atual (02/12/2026)

- **main:** v0.7.0, com a tag `v0.7.0`. O #43 (governança 06) foi mergeado por squash em
  02/12, 05:13 UTC.
- **PR #44** (`governanca-07`, rascunho, **v0.8.0**, minor): "Desktop: opções do servidor,
  titularidade e convites gerados (governança 07, convites 01)". O checkout local está nele, com
  a árvore limpa (só este HANDOFF.md fora do git).
  - **Feito em 02/12:** rebase sobre a main, push forçado (head 8bbc148) e base do #44 trocada
    para `main`; o PR ficou mergeável. Histórico abaixo.
  - (Antigo) a base do #44 era `governanca-06`. Depois do squash do #43, um merge direto
    na main conflita (`CHANGELOG.md`, `Cargo.toml`, `Cargo.lock`, `README.md`,
    `crates/api-client/src/lib.rs`, `desktop/src/chat.rs` e outros). O `governanca-06` tem a
    mesma árvore da main. O conserto é
    `git rebase --onto origin/main governanca-06 governanca-07`, que reaplica só os 8 commits do
    #44. Depois, trocar a base do PR para `main` e dar push com `--force-with-lease`. **Pedir
    o ok do usuário antes**, porque reescreve o branch remoto.
  - Commits: b72c3ff, da1a21c, efd0d4b, b6083b7, d87fc10, 71b4ba4, 7af01cc, b007ebc.
  - **Governança 07** (`.scratch/governanca/issues/07-opcoes-do-servidor.md`, com Comments de
    cada rodada):
    - botão direito no ícone do servidor: configurações, sair, ou excluir para o dono, sempre
      confirmando;
    - transferência de titularidade (`PUT /guilds/{id}/owner`; os eventos `GUILD_UPDATE`,
      `GUILD_DELETE` e `GUILD_MEMBER_ADD`);
    - Configurações como modal por cima do app (620×580). Na aba Servidor, "Transferir
      titularidade" e "Moderação" lado a lado, com "Excluir servidor" logo abaixo;
    - diálogos de transferência e de moderação com busca por nome;
    - toast verde "Convite copiado";
    - lista de membros ao vivo;
    - tons diferentes nos menus e na barra de canais;
    - "Expulsar" por último no menu do membro;
    - diálogo de adicionar servidor refeito, com Cancelar. Ele fecha ao trocar de servidor.
  - **Convites 01** (`.scratch/convites/`, com spec e `issues/01-convites-gerados.md`
    ready-for-human):
    - tabela `guild_invites` (migration `20261203000000_convites.sql`);
    - `POST /guilds/{id}/invites`, só para o dono e os moderadores (`require_inviter`): 403 para
      membro e 422 para `max_uses` fora de 1 a 100;
    - o `POST /invites/{code}` numa transação com `FOR UPDATE`. Quem já é membro não gasta uma
      entrada. Convite vencido ou esgotado dá 404;
    - no desktop, o botão "Convite" na barra de canais, no lugar do código fixo. O diálogo tem
      "Uso único" (7 dias, 1 entrada) ou "Com prazo": 30 min, 1 h, 1 dia ou 7 dias, e 1, 5, 10,
      25, 50 ou 100 entradas, ou sem limite.
  - Conferido: clippy do workspace e do web, testes de unidade e a API dos convites à mão num
    servidor meu na 3001.
  - **Falta:** o usuário rodar `scripts\teste-desktop-convites.ps1` (ainda não rodou). O
    `scripts\teste-desktop-servidor.ps1` passou antes dos últimos ajustes e foi atualizado
    depois (o código fixo saiu da barra, e o passo de copiar agora manda gerar um convite "Com
    prazo, Sem limite"). Os scripts de chat, moderação e restrições receberam a mesma troca.
    Também falta o merge do usuário. A tag `v0.8.0` só se ele pedir.

## Pendências e ideias em aberto

- `.scratch/convites/issues/02-aposentar-o-codigo-fixo.md` (`needs-triage`): o código fixo de
  cada servidor continua valendo no `POST /invites/{code}`, mas não aparece mais no desktop.
  Aposentar ou não é decisão do usuário. O web congelado ainda mostra o código fixo.
- Convites: não dá para listar nem revogar, e os vencidos não são limpos do banco.
- O diálogo de restrições do canal ainda ocupa a área de conteúdo (não é modal). O Esc não
  fecha os diálogos. O diálogo de adicionar servidor não fecha ao clicar na engrenagem.
- A skill `frontend-design:frontend-design` agora carrega. Dá para passar a UI dos modais por
  ela, se o usuário quiser.
- Visual aprovado dos modais na memória (`estilo-dos-modais.md`): reusar `modal`, `dialog_card`,
  `person`, `search_box`, `row_button`, `section_style` e `toast` em `desktop/src/chat.rs`.
- Governança: as issues 01 a 07 foram feitas. Perfil, aparência, clipes de áudio, sons, ruído,
  imagens e voz seguem como specs em `.scratch/`, sem triagem.
- Investigação antiga (amigo sem áudio, publisher que não conecta): espera o
  `%APPDATA%\Call\log.txt` dele. Detalhes na issue 06 de `desktop-ajustes`.
- Fora do código: teste de aceite com cinco pessoas por 30 min; conferir que o Render usa o
  branch `main`.

## Regras que não mudam

- Nunca pedir nem aceitar senhas, connection strings, DSNs, `SIGNUP_CODE` ou chaves no chat; não
  ler o `.env`; não commitar segredos.
- Não fazer merge, não apagar branch remoto, não criar tag ou release sem o usuário pedir.
- Render MCP só leitura; Sentry: perguntar antes.
- Não matar processos do usuário nem abrir janelas do app na tela dele (os scripts de teste
  abrem o app; quem roda é o usuário).
- Respostas em português brasileiro, no modo ponytail: fechar com o que ficou de fora e os
  riscos.
- Este arquivo não vai para o git.
