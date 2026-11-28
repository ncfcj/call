# Não dá para selecionar nem copiar o texto das mensagens no app desktop

Status: ready-for-human

## O problema

No canal de texto do app desktop (`desktop/src/chat.rs`, `message_pane`), o texto das mensagens não
pode ser selecionado com o mouse nem copiado com Ctrl+C. O widget `text` do iced só desenha o texto;
não tem seleção.

## O que fazer

O mínimo esperado: selecionar um trecho de uma mensagem e copiar (Ctrl+C ou menu). Opções a avaliar:

- Ver se a versão do iced em uso já tem texto selecionável (ou um `text_editor` só de leitura que
  permita seleção sem editar) e usar nas mensagens.
- Se não houver: copiar a mensagem inteira por um botão ou menu de contexto (clique direito) em
  cada mensagem, com `iced::clipboard::write`, como o "copiar" do convite.
- Conferir o custo: um editor por mensagem pode pesar na memória e na rolagem de canais longos
  (meta da etapa 4e).

## Como conferir

Abrir um canal com mensagens, selecionar parte de uma, Ctrl+C e colar em outro programa: sai o
trecho selecionado.

## Comments

- Triagem: o iced 0.14 não tem texto selecionável, mas o `text_editor` aceita só as ações que
  não editam (clicar, arrastar, duplo e triplo clique, Ctrl+A e Ctrl+C) quando o `on_action`
  ignora as de edição. Cada mensagem do canal aberto ganha um `text_editor::Content`; os dos
  outros canais são soltos, então a memória acompanha só o canal na tela. A rolagem passa: dentro
  da lista, o editor tem altura sem limite e não segura a roda do mouse.
- Limite: a seleção fica dentro de uma mensagem; não dá para marcar várias de uma vez.
- Feita no PR da issue 02 (v0.1.2). Falta o teste manual: `scripts\teste-desktop-copiar.ps1`.
