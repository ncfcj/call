# Tela de atualização na abertura, com as novidades

Status: ready-for-human
Depende de: 01

## O que fazer

- **Na abertura, com versão nova:** uma tela no lugar do "Conferindo sessão" e do chat (`Screen`
  em `desktop/src/main.rs`).
  - Mostra "Atualizando para a versão X", a lista do `Update::body` e o andamento.
  - O instalador fecha e reabre o app, como hoje.
- **Falha:** o erro, "Tentar de novo" e "Continuar sem atualizar", que segue para a tela de
  sempre.
- **Faixa do topo:** ganha "Ver novidades", que abre a mesma lista num modal.
- **Sem `body`:** release antiga, sem `notes`. A tela mostra só a versão.

## Como conferir

Script em `scripts/` que aponta o atualizador para um `latest.json` local (ou uma release de
teste) com versão maior, e confere a tela, a lista e o "Continuar sem atualizar".

## Comments

- `update_screen` em `State` (`desktop/src/main.rs`): ligada quando a procura da abertura acha
  versão nova e o app instala sozinho. Enquanto ligada, o `view` mostra só a tela de atualização;
  a sessão continua abrindo por baixo, e "Continuar sem atualizar" cai direto nela.
- As novidades vêm do `Update::body` (o `notes` do `latest.json`), quebradas em itens por
  `update::notes` (com teste de unidade). Sem `notes` (releases até a v0.1.5), a tela mostra só a
  versão.
- A faixa do topo ganhou "Ver novidades", que abre a lista num cartão sobre o app; fecha com
  "Fechar" ou com um clique fora.
- `CALL_UPDATE_URL` aponta o atualizador para outro `latest.json` e liga a procura também no
  `cargo run`: é o que o `scripts\teste-desktop-atualizacao.ps1` usa, com um servidor local e um
  instalador que não existe (a falha é de propósito).
- Versão 0.1.7 (a 0.1.6 é do PR #22, ainda aberto). Sem Esc para fechar a lista: só botão e
  clique fora.
