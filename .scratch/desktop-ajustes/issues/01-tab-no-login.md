# Tab não passa do usuário para a senha, e Enter não entra, no login do app desktop

Status: ready-for-agent

## O problema

Na tela de login (e de cadastro) do app desktop (`desktop/src/main.rs`, `auth_view`), apertar Tab
no campo de usuário não leva o foco para a senha. O iced não move o foco entre `text_input`
sozinho.

## O que fazer

- Tab vai para o próximo campo; Shift+Tab, para o anterior (usuário, nome, senha, convite, na
  ordem da tela).
- Caminho provável: escutar Tab com `iced::keyboard::listen`/`on_key_press` numa subscription da
  tela de login e responder com `iced::widget::operation::focus_next()` / `focus_previous()`.
- Enter entra (ou cria a conta) mesmo sem nenhum campo com o foco, como apertar o botão Entrar.
  Dentro de um campo, o Enter já envia pelo `on_submit`.

## Como conferir

Abrir o app, digitar o usuário, Tab, digitar a senha, Enter: entra. Clicar fora dos campos e
apertar Enter também entra.

## Comments

- Resolvida no PR #16 (v0.1.1).
