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

## Estado atual (03/12/2026)

- **main:** v0.11.0 (#49, atualização silenciosa), com a tag `v0.11.0`; o `release.yml` publicou
  o instalador e o `latest.json`. Quem está na 0.10.0 atualiza pelo modo antigo, com janela.
- **Em aberto:** o cenário 3 do `scripts	este-desktop-atualizacao-silenciosa.ps1` (instalar ao
  fechar) falhou na rodada de 02/12, que ainda era o script antigo. Nenhum instalador foi
  lançado: ao fechar, o download não estava pronto. O 9716d82 pôs no log "rodando o
  instalador" e "fechando sem instalar; o download <estado>". Se falhar de novo, pedir as linhas
  `atualização:` do `%APPDATA%\Call\log.txt`.

## Pendências e ideias em aberto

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
