# Janela de transmitir a tela

Status: needs-info (falta escolher entre as opções A, B e C)
Prioridade: alta (pedido de 26/12/2026)
Depende de: o som na tela inteira, que tem PR próprio
Bloqueia: nada

## Objetivo

Escolher o que transmitir sem erro e sem demora. Quem usa está numa chamada, muitas vezes com um jogo
aberto. O pior erro é mostrar à sala o que não queria; o segundo, transmitir sem som sem perceber.

## Já feito: o som vem marcado

A caixa do som abre marcada (`SharePicker::opening`, em `desktop/src/chat.rs`). Trocando uma janela
que está no ar sem som, por escolha da pessoa, ela abre desmarcada.

## O que há de ruim na janela de hoje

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

**Recomendação: B.** É a única em que a pessoa vê, em tamanho legível, o que a sala vai ver, e o som e a
qualidade ficam ao lado do botão que transmite. O preço é um clique a mais que a C.

## Regras que valem para qualquer opção

- O botão diz o que vai acontecer: "Transmitir com som" ou "Transmitir sem som" (na C, a caixa no topo).
- O texto do som muda com a escolha. Janela: "Só o som deste programa". Tela: "Todos os programas, até os
  avisos. A chamada não." Não existe som de um monitor só: é o do computador inteiro.
- Windows anterior ao 10 versão 2004: a caixa fica desligada e diz por quê.
- Qualidade: a máxima da fonte continua sendo a padrão. Todas as de `screen::QUALITIES` continuam
  disponíveis; as que passam do tamanho da fonte não aparecem.
- Trocando o que está no ar: o botão diz "Trocar para esta", e a atual segue até a nova abrir.
- Enter transmite, Esc fecha, setas mudam a escolha (na A e na B). Os botões do iced não recebem foco.
- Nada é transmitido antes do botão: a prévia é só local.
- Estados: procurando, janela minimizada, janela fechada, sem som, título comprido.

## Prévia ao vivo (só na B)

- Reusa a captura (`capture::Capturer`) e o `Tap` da prévia de quem transmite: uma fonte por vez, em
  640 × 360 e uns 15 quadros por segundo.
- Trocar de item ou fechar a janela encerra a captura anterior. Medir CPU e memória com a janela aberta.
- Escolher a tela em que o Call está mostra o Call dentro da prévia, repetido: conferir se incomoda e, se
  sim, congelar a imagem nesse caso.

## Fora do escopo

- Como o som é capturado, e a janela no Android (lá é a do sistema).
- Buscar janela pelo nome.

## Plano de testes

- Unidade: som inicial (feito), qualidades oferecidas para cada fonte, escolha inicial e escolha que some
  quando a janela fecha.
- Funcional no Windows (`scripts/teste-janela-de-transmitir.ps1`, a criar): dois monitores, janela
  minimizada, janela fechada com o diálogo aberto, troca no ar, tema claro e janela de 960 × 600.
- Regressão: `scripts/teste-compartilhamento-de-tela.ps1`.
