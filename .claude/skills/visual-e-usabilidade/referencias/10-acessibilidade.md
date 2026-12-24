# 10. Acessibilidade

Muita gente tem limite permanente, passageiro ou do momento: quem não ouve, quem está num lugar barulhento e
quem está com o fone na outra orelha precisam da mesma legenda. É requisito, não acabamento.

## Normas

| Norma | O que cobre | Uso |
|---|---|---|
| WCAG 2.2 (W3C) | conteúdo web; seus critérios servem de régua para qualquer tela | mire o nível **AA** |
| WCAG 3.0 | rascunho; sem algoritmo de contraste definido em abril de 2026 | acompanhe, não adote |
| ABNT NBR 17225:2025 | web, baseada na WCAG 2.2 | referência no Brasil |
| ABNT NBR 17060:2022 | aplicativos móveis | referência para o Android |
| Lei 13.146/2015 (LBI), art. 63 | obriga sites de empresas e do governo a serem acessíveis | base legal |

O CGI.br recomenda as duas normas da ABNT como referência e propôs, em 2026, que a lei as cite e inclua
aplicativos. [norma: nota técnica do CGI.br, 2026] Para saber a obrigação de um caso concreto, consulte um
advogado.

## Os critérios que mais aparecem em app

| Critério | Nível | Em uma frase |
|---|---|---|
| 1.1.1 | A | todo ícone que informa tem nome |
| 1.3.1 | A | título é título, lista é lista, para o leitor de tela também |
| 1.4.1 | A | cor não é o único sinal |
| 1.4.3 | AA | texto 4,5:1 |
| 1.4.4 | AA | texto a 200% sem perder conteúdo |
| 1.4.11 | AA | ícone e controle 3:1 |
| 1.4.13 | AA | dica fecha com Esc, aceita o mouse em cima e não some sozinha |
| 2.1.1 e 2.1.2 | A | tudo pelo teclado, e sem ficar preso |
| 2.2.2 e 2.3.1 | A | dá para pausar; nada pisca mais de 3 vezes por segundo |
| 2.4.3 e 2.4.7 | A e AA | ordem do foco faz sentido, e o foco é visível |
| 2.4.11 | AA | o item em foco não fica escondido atrás de outro |
| 2.5.7 | AA | o que se arrasta também se faz com cliques |
| 2.5.8 | AA | alvo de 24 × 24, ou com espaço em volta |
| 3.3.1 e 3.3.3 | A e AA | o erro é dito em texto, com sugestão |
| 3.3.7 | A | não pedir de novo o que já foi informado |
| 3.3.8 | AA | entrar sem teste de memória: aceite colar a senha e gerenciador |
| 4.1.2 e 4.1.3 | A e AA | nome, papel, estado, e avisos anunciados sem roubar o foco |

[norma: WCAG 2.2]

## Teclado

- **Tab** anda entre grupos; **setas** andam dentro de um grupo (lista, abas, menu).
- **Enter** ativa, **Espaço** aciona, **Esc** fecha o que abriu por último.
- Foco visível: anel de 2 px, 3:1 contra o que está atrás, por fora do controle.
- Ao fechar um diálogo, o foco volta para quem o abriu. Ao apagar um item, vai para o vizinho.
- Atalho global que conflita com jogo ou sistema precisa ser trocável.
- Mostre o atalho na dica e no menu.

## Leitor de tela

O nome diz o que é, o papel diz o tipo, o estado diz como está: "Microfone, botão, desligado".

- Não ponha "botão" no nome. Não descreva o desenho do ícone; diga a ação.
- Avatar ao lado do nome: enfeite, sem nome próprio, para não repetir.
- Mensagem nova, erro e queda da conexão são anunciados com educação, sem mover o foco.
- "Está falando" muda várias vezes por segundo: **não** anuncie.

## Letra grande e zoom

- Teste a 200%. Altura fixa em pixels corta texto: use mínimo, não fixo.
- Android: use `sp` no texto. Desde o Android 14 a escala vai a 200% e cresce menos nos textos já grandes.
- Windows: a escala da tela vai de 100% a 300%; confira 125% e 150%, as comuns em notebook.
- O que não pode crescer (iniciais no avatar) fica proporcional ao recipiente.

## Temas de contraste do Windows

São outra coisa que o escuro: uma paleta curta, escolhida pela pessoa, com 7:1 ou mais, em pares fixos (fundo da
janela com texto da janela, seleção com texto da seleção). [produto: Microsoft] Um app que desenha tudo sozinho
não os segue de graça. O mínimo honesto é um tema de alto contraste próprio ([04](04-paletas.md)).

## O limite do nosso desktop

O iced 0.14 **não expõe a árvore de acessibilidade**: um leitor de tela não enxerga os controles. Só os campos
de texto recebem foco pelo Tab; botões, não. [código] Isso não se resolve com cuidado na tela: depende da
biblioteca ou de trabalho nosso nela. Enquanto isso, faça o que está ao alcance: contraste, tamanho, atalhos
para as ações principais, redundância de sinal. E não diga que o app é "totalmente acessível".

No Android, o Compose dá quase tudo pronto; o trabalho é nomear bem ([12](12-compose.md)).

## Roteiro de verificação, 10 minutos

1. Largue o mouse e faça a tarefa principal.
2. Meça os pares de cor novos com `scripts/paletas.py par`.
3. Veja a captura em tons de cinza: ainda dá para saber o que está ligado?
4. Aumente a letra ou a escala a 200%.
5. Android: ligue o TalkBack, feche os olhos e faça a tarefa. Rode o Accessibility Scanner.
6. Confira nomes compridos e o menor tamanho de janela.

Ferramentas automáticas acham só parte dos problemas. O roteiro manual acha o que impede o uso.
