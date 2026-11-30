# Tamanho mínimo da janela do app desktop

Status: ready-for-human

## O problema

A janela do app pode ser encolhida até quase sumir. Abaixo de uma certa largura ou altura, partes
da tela ficam cortadas ou espremidas: a lista de mensagens, o campo de digitar, o painel de voz
embaixo da lista de canais, os diálogos (Configurações, novidades).

## O que se sabe

- A janela abre em 1100×720 (`iced::window::Settings` em `desktop/src/main.rs`) e não tem
  `min_size`.
- **Colunas de largura fixa:**
  - barra dos servidores, 72 (`guild_bar`);
  - canais, 240 (`channel_sidebar`);
  - membros, 240 (`member_list`).
  
  Com elas, sobram para as mensagens a largura da janela menos 552.
- **Cartões de largura fixa:**
  - Configurações, 420×380;
  - novidades, 420;
  - tela de atualização, 460;
  - login, até 380.

## O que fazer

- Dar à janela um `min_size` em que tudo continua visível e usável:
  - a lista de mensagens com espaço para ler uma linha;
  - o campo de digitar;
  - o painel de voz com os botões;
  - os diálogos inteiros.
- Ponto de partida: **960×600**. Isso dá 72+240+240 e ~400 para as mensagens, e a altura cabe a
  lista de canais com o painel de voz embaixo. Confirmar encolhendo a janela com uma chamada
  aberta e as Configurações abertas.
- Se 960 for largo demais para telas pequenas, a alternativa é esconder a lista de membros abaixo
  de uma largura, em vez de exigir mais janela. Isso fica para outra issue, se for preciso.

## Como conferir

Script em `scripts/`: abrir o app, entrar num canal de voz, tentar encolher a janela ao máximo
pela borda e pelo canto. Ela para no mínimo, e com ela no mínimo:
- as mensagens, o campo de digitar e o painel de voz aparecem inteiros;
- as Configurações (Áudio e Sobre) cabem sem cortar o "Fechar".

## Comments

- `min_size: Some(Size::new(960.0, 600.0))` no `iced::window::Settings` de `desktop/src/main.rs`.
  O Windows impede encolher abaixo disso, pela borda e pelo canto.
- Versão 0.1.8: a 0.1.6 é do PR #22 e a 0.1.7, do #25. Sem linha no `CHANGELOG.md`, porque ele
  ainda não está na `main` (PR #24); a linha entra quando o branch for atualizado com ela.
- Não conferido aqui: se 960×600 deixa tudo visível de fato. É o teste do usuário com
  `scripts\teste-desktop-janela.ps1`; se algo cortar, sobe o mínimo.
