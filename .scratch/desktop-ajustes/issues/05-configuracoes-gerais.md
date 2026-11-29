# Botão de configurações gerais no app desktop

Status: resolved

## O que fazer

- Um botão "Configurações" no app desktop (perto de "Sair" e dos botões de voz, em
  `channel_sidebar`, `desktop/src/chat.rs`) que abre um diálogo com seções.
- Seção **Áudio**: as mesmas opções do diálogo do botão "Áudio" de hoje (`audio_settings`):
  microfone, saída e Push-to-Talk. Reaproveitar o mesmo código, sem duplicar.
- Seção **Sobre**: o nome do app e a versão (`env!("CARGO_PKG_VERSION")`, a mesma que o
  atualizador usa em `desktop/src/update.rs`).
- A decidir: o botão "Áudio" continua como atalho para a seção Áudio ou sai.

## Como conferir

Abrir Configurações: a seção Áudio troca o microfone e a tecla do Push-to-Talk como o diálogo de
hoje, e a seção Sobre mostra a mesma versão do instalador (ex.: 0.1.0).

## Comments

- "Configurações" fica na linha do seu nome, ao lado de "Sair", e abre um diálogo com as abas
  Áudio e Sobre. A seção Áudio é o diálogo de antes, sem código duplicado; Sobre mostra o nome e
  `env!("CARGO_PKG_VERSION")`.
- Decidido: o botão "Áudio" continua, como atalho para a seção Áudio (é o mesmo diálogo).
- Revisto na validação: "Configurações" e "Áudio" faziam a mesma coisa. Os dois saíram do painel
  de baixo; as Configurações abrem por uma engrenagem (`desktop/assets/gear.svg`, recurso `svg` do
  iced) presa no fim da coluna dos servidores (`guild_bar`).
- Também na validação: o diálogo tem altura fixa entre as abas (420×380), a seção Áudio perdeu
  os textos de explicação, a engrenagem é preta e o nome dos botões da barra de servidores
  aparece numa caixa escura, em branco e negrito (`bar_tip`).
- Feita no PR #20 (v0.1.4). Testada e aprovada pelo usuário em 29/11/2026 com
  `scripts\teste-desktop-configuracoes.ps1`. Fechada.
