# Janela de transmitir a tela

Status: ready-for-human (feito; falta conferir no Windows)
Prioridade: alta (pedido de 26/12/2026)
Depende de: `compartilhamento-de-tela` 02, o som na tela inteira
Bloqueia: nada

## Objetivo

Escolher o que transmitir sem erro e sem demora. Quem usa está numa chamada, muitas vezes com um jogo
aberto. O pior erro é mostrar à sala o que não queria; o segundo, transmitir sem som sem perceber.

## Decidido

O Nilton escolheu a opção **B, Prévia grande**, em 26/12/2026. O som abre marcado; trocando o que está
no ar sem som, a caixa abre desmarcada.

## O que havia de ruim na janela de antes

- Clicar numa miniatura já transmite: um clique errado mostra a tela errada para a sala.
- A caixa do som e a qualidade ficam embaixo, e o clique que transmite vem antes delas.
- Telas e janelas ficam em abas: não dá para comparar, e as janelas ficam escondidas.
- As miniaturas são pequenas, e a janela parecida com outra só se distingue pelo título cortado.

## As opções

Desenhos: quadro "Call: opções para a janela de compartilhar". Todas usam a paleta, as fontes e as peças atuais.

| | A. Vitrine | B. Prévia grande | C. Um clique |
|---|---|---|---|
| Como é | Telas e janelas numa grade só, sem abas | Lista à esquerda, prévia grande à direita | Painel preso ao botão da barra de cima |
| Cliques até transmitir | 2, contando o de abrir | 2; mais 1 se não for a tela principal | 2 |
| Confere antes de ir ao ar | miniatura média | imagem grande e ao vivo | não |
| Muitas janelas abertas | rola a grade | rola uma lista compacta | rola o painel |
| Trabalho | menor | maior: a prévia ao vivo é nova | médio |

Na A, a tela principal já vem escolhida, então valem os mesmos cliques da B.

Na B a pessoa vê, em tamanho legível, o que a sala vai ver, e o som e a qualidade ficam ao lado do botão que
transmite. O preço é um clique a mais que a C.

## Regras

- O botão diz o que vai acontecer: "Transmitir com som" ou "Transmitir sem som".
- O texto do som muda com a escolha. Janela: "Só o som deste programa". Tela: "Todos os programas, até os
  avisos. A chamada não." Não existe som de um monitor só: é o do computador inteiro.
- Windows anterior ao 10 versão 2004: a caixa fica desligada e diz por quê.
- Qualidade: a maior, a da fonte, já vem escolhida, com a resolução que vai ao ar no lugar de "Máxima"
  (pedido de 26/12): "1440p", "4K" ou, fora do 16:9 e nas janelas, "1920 × 1200". Sem medida ainda, "Até 4K". As outras alturas de `screen::QUALITIES` só
  aparecem quando mudam a imagem dessa fonte. O 480p só existe a 30 quadros por segundo.
- A tela principal já vem escolhida; trocando, vem o que está no ar. O botão diz "Trocar para esta", e a atual segue até a nova abrir.
- Enter transmite, Esc fecha, setas mudam a escolha na lista. Os botões do iced não
  recebem foco, e a conversa por baixo o perde ao abrir, para o Enter não enviar uma mensagem.
- Nada é transmitido antes do botão: a prévia é só local.
- Estados: procurando, janela minimizada, janela fechada, sem som, título comprido.

## Como foi feito

- A janela é o `desktop/src/chat/share.rs`. A prévia é a `screen::peek`: uma thread captura a fonte escolhida
  em até 1280 × 720 e uns 15 quadros por segundo, e entrega pelo mesmo `Tap` da prévia de quem transmite.
- Trocar de fonte ou fechar a janela larga a `Peek`, e a captura anterior acaba.
- O nome do programa sai do fim do título da janela ("notas.txt - Bloco de Notas").
- A tela em que o Call está mostra o Call dentro da prévia, repetido. Conferir se incomoda.

## Fora do escopo

- Como o som é capturado, e a janela no Android (lá é a do sistema).
- Buscar janela pelo nome.

## Plano de testes

- Unidade (feito): som e escolha iniciais, qualidades oferecidas para cada fonte, janela que fechou, setas.
- Funcional no Windows (`scripts/teste-compartilhamento-de-tela.ps1`): a parte 4c e as outras que passam
  pela janela. À parte, dois monitores, tema claro e janela de 960 × 600.
- Medir CPU e memória com a janela aberta, na tela inteira e numa janela.
