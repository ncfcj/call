# 06. Layout e forma

## Espaço

**Escala:** 4, 8, 12, 16, 24, 32 (e 48 em telas grandes). Valor fora dela só como ajuste ótico, com
comentário.

| Relação | Espaço |
|---|---|
| Ícone e seu rótulo; nome e hora | 4 a 8 |
| Itens do mesmo grupo; botões vizinhos | 8 |
| Controle e texto de apoio | 8 a 12 |
| Borda do painel ao conteúdo | 12 a 16 |
| Entre grupos | 24 |
| Entre seções de uma página | 32 ou mais |

O Windows usa 8 entre botões, 12 entre áreas de conteúdo e 16 da borda ao texto. [produto]

- **De dentro menor que de fora.** O título fica mais perto do que ele apresenta do que do que veio antes.
- **Espaço antes de linha, linha antes de caixa.** Suba um degrau só quando o anterior não separou.
- Caixa dentro de caixa: tire uma.
- Botão com texto: mais espaço nas laterais que em cima (por exemplo, 8 e 14).

## Alinhamento

- Poucas linhas verticais. Conte quantos começos de texto diferentes existem: acima de três por painel, algo
  está solto.
- Texto com ícone: alinhe pelo centro da altura da linha, e confira na captura. Ícones óticos precisam de 1 px
  de ajuste às vezes.
- Todos os controles da mesma linha têm a mesma altura.
- Reserve o lugar do que vai aparecer (borda transparente, espaço do selo). Nada pula quando o estado muda.

## Hierarquia

Ferramentas, da mais barata à mais cara: posição, espaço, peso, cor atenuada, tamanho, cor viva, movimento.
**Enfraquecer o resto** funciona melhor que gritar o principal. [livro: Refactoring UI]

- Conteúdo pesa mais que navegação. A Linear deixou a barra lateral mais apagada para a área principal
  aparecer, reduziu ícones e tirou bordas que tinham se acumulado. [produto]
- Uma ação principal cheia por tela. As outras, neutras ou só texto.

## Densidade

Densidade boa é informação útil por área, não aperto. App de uso diário aguenta mais densidade que uma página
visitada uma vez.

| Elemento | Compacto (mouse) | Confortável (mouse) | Toque |
|---|---|---|---|
| Linha de lista | 28 a 32 | 36 a 40 | 56 dp |
| Botão | 32 | 36 a 40 | 48 dp |
| Ícone | 16 | 20 | 24 dp |

Dar a opção de densidade é melhor que escolher por todos; quem mora no app costuma querer o compacto. Mudar a
densidade de um app já conhecido gera reclamação: anuncie e deixe voltar.

## Janela e tamanhos de tela

- Desenhe primeiro no **menor** tamanho aceito, depois no maior. No Call, 960 × 600.
- Decida o que some, o que encolhe e o que rola. Conteúdo principal nunca some.
- Tela larga: não estique. Limite a largura do texto e dos formulários (420 a 560 px) e use a sobra para um
  segundo painel ou para respirar.
- Rolagem em uma direção só por área. Painel que rola dentro de painel que rola confunde.
- Android: classes de largura em dp, menos de 600, 600 a 839, 840 a 1199, 1200 a 1599 e 1600 ou mais.
  [produto]

## Estruturas de navegação

| Estrutura | Boa quando | Cuidado |
|---|---|---|
| Barra lateral | muitos destinos, uso longo no desktop | precisa de grupos e de um caminho rápido (busca) |
| Abas em cima | 2 a 6 seções irmãs | não rolam bem com muitas |
| Barra de baixo | 3 a 5 destinos no celular | rótulo sempre visível |
| Árvore | hierarquia real que a pessoa montou | guarde o que está aberto |
| Busca de comandos (Ctrl+K) | muita gente com muitos itens | complementa; não substitui o que se vê |
| Gaveta | detalhe usado às vezes | feche por padrão, com botão visível |

O redesenho do Slack ensina: recursos somados aos poucos deixaram mais de uma dezena de alvos no cabeçalho; os
testes mostraram que gente nova usa o botão direito, que seções recolhíveis devem começar abertas e que o
óbvio vence o esperto (o botão flutuante de escrever foi ignorado no desktop). [produto]

## Forma

- **Raio** por nível, em escala: 4 (selo, dica), 8 (botão, campo, linha, menu), 12 (diálogo).
- Encaixe: raio de fora = raio de dentro + espaço entre eles. Com 8 dentro e 4 de folga, 12 fora.
- Forma é identidade. Escolha uma regra e siga. Hoje o Discord usa **círculo para gente e quadrado
  arredondado para coisas** (servidores, apps). [produto] Copiar essa dupla é ficar parecido.

## Profundidade

Escolha **um** recurso por nível: degrau de tom, linha de 1 px ou sombra. No escuro, tom. Menu e diálogo podem
somar uma linha, porque flutuam sobre qualquer coisa. Brilho colorido em volta de botão não é profundidade.

## Ícones

- **Um conjunto só**, no mesmo traço, no mesmo tamanho nominal. Misturar dois se nota.
- Rótulo visível sempre que couber. Poucos são quase universais (casa, imprimir, busca); num estudo, ninguém
  clicou no ícone de relógio que abria o histórico. [produto: NN/g] Dica no mouse ajuda, mas não existe no
  toque.
- Aceitáveis sem rótulo numa barra de chamada, pelo costume: microfone, câmera, compartilhar tela, desligar.
  Com dica e nome acessível.
- Estado ligado e desligado: mude a **forma** (traço cortado), não só a cor.
- Emoji não é ícone: muda de desenho em cada sistema.
- Nada de ícone dentro de quadradinho colorido em cada item de lista.

| Conjunto | Licença | Notas |
|---|---|---|
| [Lucide](https://lucide.dev) | ISC | traço único, amplo. Recomendado na spec do Call |
| [Phosphor](https://phosphoricons.com) | MIT | seis pesos, útil para ligado e desligado |
| [Tabler](https://tabler.io/icons) | MIT | muito amplo, traço |
| [Material Symbols](https://fonts.google.com/icons) | Apache 2.0 | natural no Android |

Copie só os SVGs usados, com o aviso de licença. As licenças foram conferidas nos repositórios em 24/12/2026.
