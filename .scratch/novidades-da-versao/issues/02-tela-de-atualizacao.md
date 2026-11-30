# Tela de atualização na abertura, com as novidades

Status: ready-for-agent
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
