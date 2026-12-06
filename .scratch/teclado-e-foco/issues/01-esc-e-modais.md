# Esc fecha os diálogos; restrições e adicionar servidor como modais

Status: ready-for-human
Prioridade: média (6)
Depende de: nada

## O que fazer

Parte da Fase 6d (teclado e foco) do `Plano de MVP.md`, com as pendências do handoff:

- Esc fecha o diálogo de cima (um por vez, na ordem das camadas), depois o menu do botão direito
  e, por último, a tela cheia. Funciona com um campo em foco. A chamada recebida não fecha com
  Esc. Gravando uma tecla de atalho, o Esc continua sendo dela.
- Clicar na sombra, fora do diálogo, fecha o de cima, como o Esc.
- O diálogo de restrições do canal vira modal, como os outros.
- O diálogo de adicionar servidor também vira modal. A engrenagem fica atrás do modal e não abre
  mais as Configurações com ele aberto: é assim que ele "fecha na engrenagem".

Fora: Tab em ordem lógica em todas as telas, Enter nos diálogos sem campo e atalhos nas dicas.

## Como conferir

`scripts/teste-desktop-esc.ps1`.

## Comments

### 06/12/2026 — implementado, v0.18.1

- `Msg::Escape` no lugar do `FullScreenKey`; `Chat::escape` escolhe o que fechar e reusa as
  mensagens dos botões Cancelar (Configurações param o teste do microfone e o toque, como antes).
- O Esc vem do `iced::event::listen_with`, que vê a tecla mesmo quando um campo a captura (o
  `keyboard::listen` só vê as ignoradas, e o primeiro Esc só tiraria o foco).
- Sem teste automático da ordem: montar um `Chat` pede a API e o áudio. Fica no script.
