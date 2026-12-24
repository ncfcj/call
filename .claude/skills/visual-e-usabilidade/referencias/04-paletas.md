# 04. Paletas

Oito paletas prontas, com todos os papéis do [03](03-cor.md) e todos os pares medidos por
`scripts/paletas.py`. A fonte dos valores é [`scripts/paletas.json`](../scripts/paletas.json); se a tabela
abaixo divergir, vale o arquivo. A imagem [paletas.png](paletas.png) mostra cada uma numa tela de exemplo.

## Qual escolher

| Paleta | Modo | Para | Cuidado |
|---|---|---|---|
| **Grafite e brasa** | escuro | App de voz e chat, usado à noite. É a opção A da spec `refatoracao-visual` do Call | Laranja e vermelho são vizinhos: o perigo foi para o rosado |
| **Névoa e brasa** | claro | O par claro da anterior | Muitos pares próximos no daltonismo: forma e texto são obrigatórios |
| **Petróleo e lima** | escuro | Ferramenta, painel técnico. É a opção B da spec | A lima chama muito. Use só na ação principal |
| **Papel e garrafa** | claro | Leitura longa, app calmo. É a opção C da spec | Creme de fundo é um visual muito repetido hoje; peça outra marca própria na fonte ou na forma |
| **Ameixa e manteiga** | escuro | Social, música, noite | O destaque amarelo fica perto do aviso: o aviso virou laranja |
| **Musgo e rosa** | escuro | Identidade forte com fundo discreto | Rosa e vermelho pedem ícone no perigo |
| **Areia e tinta** | claro | Muito texto, tabela, administração | O azul-tinta sozinho é sóbrio; a marca vem da fonte |
| **Alto contraste** | escuro | Opção de acessibilidade em qualquer app | Não substitui os temas de contraste do Windows |

Nenhuma foi testada com pessoas. O que está provado é o contraste, a distância entre estados e a simulação de
daltonismo.

## Valores

| Papel | Grafite e brasa | Névoa e brasa | Petróleo e lima | Papel e garrafa |
|---|---|---|---|---|
| `fundo` | `#171513` | `#f1f4f5` | `#0f1a1c` | `#f4efe6` |
| `painel` | `#1f1c19` | `#e7eaeb` | `#142326` | `#ebe4d8` |
| `elevado` | `#2a2622` | `#dcdedf` | `#1b2e31` | `#e0d7c8` |
| `realce` | `#36302b` | `#cfd1d2` | `#24393d` | `#d3c8b6` |
| `flutuante` | `#0e0a08` | `#fbfcfc` | `#020e10` | `#fefbf7` |
| `divisoria` | `#46413e` | `#bbbebf` | `#354649` | `#c2bdb2` |
| `borda_campo` | `#787069` | `#797d7d` | `#6c7779` | `#7d7870` |
| `texto` | `#ede6dc` | `#191b1c` | `#e3eeee` | `#1f1b16` |
| `atenuado` | `#a89f94` | `#555959` | `#93a8aa` | `#5b5248` |
| `destaque` | `#e8743b` | `#ba4f1f` | `#c6f05a` | `#1f5c4a` |
| `sobre_destaque` | `#1a0f08` | `#fdf9f8` | `#152005` | `#ffffff` |
| `destaque_texto` | `#ed7940` | `#9b3700` | `#c6f05a` | `#1f5c4a` |
| `falando` | `#6fe79f` | `#05844b` | `#4cd7c8` | `#297d22` |
| `aviso` | `#e7bf57` | `#6f5503` | `#e7bf57` | `#695002` |
| `perigo` | `#ff688d` | `#9c113f` | `#fd746c` | `#a31c23` |
| `perigo_cheio` | `#c53760` | `#c6375c` | `#c8393a` | `#c8393a` |
| texto, pior fundo | 10,5 | 11,3 | 10,3 | 10,4 |
| atenuado, pior fundo | 5,0 | 4,6 | 4,9 | 4,6 |

| Papel | Ameixa e manteiga | Musgo e rosa | Areia e tinta | Alto contraste |
|---|---|---|---|---|
| `fundo` | `#1c1117` | `#121610` | `#f4f3f0` | `#000000` |
| `painel` | `#25191f` | `#1a1e18` | `#eae9e6` | `#0f0f0f` |
| `elevado` | `#2f2229` | `#242821` | `#dfdeda` | `#1a1a1a` |
| `realce` | `#3b2e35` | `#30352d` | `#d2d1cd` | `#292929` |
| `flutuante` | `#12070d` | `#090d07` | `#fcfcfa` | `#000000` |
| `divisoria` | `#4b3e45` | `#3f443d` | `#bfbeb9` | `#7a7a7a` |
| `borda_campo` | `#7e6c75` | `#6d746a` | `#7e7d78` | `#a0a0a0` |
| `texto` | `#f1e1e9` | `#e2e8df` | `#1b1b17` | `#ffffff` |
| `atenuado` | `#a997a0` | `#989f95` | `#595854` | `#b6b6b6` |
| `destaque` | `#f3de90` | `#f2a3c1` | `#23436c` | `#4ae9f9` |
| `sobre_destaque` | `#161103` | `#1c0c12` | `#f8fafd` | `#001518` |
| `destaque_texto` | `#f3de90` | `#f2a3c1` | `#23436c` | `#4ae9f9` |
| `falando` | `#6fe79f` | `#6fe79f` | `#05844b` | `#61f38b` |
| `aviso` | `#fb9f44` | `#e7bf57` | `#6f5503` | `#f9e03f` |
| `perigo` | `#fa706a` | `#ff6f61` | `#a51e24` | `#ff99a1` |
| `perigo_cheio` | `#c8393a` | `#c83b32` | `#c8393a` | `#a9133a` |
| texto, pior fundo | 10,2 | 10,1 | 11,3 | 14,5 |
| atenuado, pior fundo | 4,7 | 4,6 | 4,7 | 7,2 |
**Cores de pessoa** (fundo do avatar com iniciais brancas, 4,5:1 ou mais), as mesmas em todas menos na de
alto contraste: `#a45859 #9c622f #7a7424 #3f7f4f #017f7f #2f77a4 #6c68a9 #925b8d`. Escolha pela
identificação da pessoa, com uma função que não muda entre versões. Com oito cores, pessoas diferentes vão
repetir: a cor ajuda a achar, não identifica.

## O que a medição mostrou nas opções da spec

As opções A, B e C da `refatoracao-visual` (09/12/2026) foram medidas como estão escritas lá:

| Opção | O que não passa | Correção usada aqui |
|---|---|---|
| A | Destaque `#e8743b` e perigo `#f0675a` quase iguais (distância 0,05 no Oklab). Perigo com 4,21:1 e destaque como texto com 4,33:1 no realce | perigo `#ff688d`; `destaque_texto` `#ed7940`; falando mais claro, `#6fe79f` |
| B | Perigo com 4,38:1 no realce | perigo `#fd746c`; falando para o ciano, `#4cd7c8`, longe da lima |
| C | Aviso 3,59:1, perigo 3,96:1 e atenuado 4,42:1 no realce; verde de falando perto do destaque | aviso `#695002`, perigo `#a31c23`, atenuado `#5b5248`, falando `#297d22` |

Um botão "Sair" quase da cor do botão "Entrar" é um erro de uso, não um detalhe. As superfícies, o texto e o
destaque das três ficaram como na spec.

## Paletas conhecidas

O iced 0.14 já traz estas prontas em `iced::Theme`. Medidas com os valores de lá, só sobre o fundo base:

| Paleta | Texto | Destaque | Perigo | Observação |
|---|---|---|---|---|
| Catppuccin Mocha | 11,3 | 7,8 | 7,1 | a mais folgada das escuras com cor |
| Catppuccin Macchiato | 9,9 | 6,6 | 6,0 | |
| Tokyo Night | 7,0 | 8,1 | 6,5 | texto azulado |
| Nightfly | 10,1 | 8,0 | 5,6 | |
| Dracula | 13,4 | 5,9 | 4,5 | roxo: vizinha do Discord |
| Nord | 10,8 | 6,0 | **3,1** | perigo não serve para texto |
| Gruvbox escuro | 13,0 | **3,5** | **2,7** | destaque e perigo só com texto por cima |
| Kanagawa Dragon | 10,8 | **1,4** | 5,2 | destaque quase da cor do fundo |
| Solarized claro | **4,1** | **2,9** | 4,3 | o texto comum já reprova |
| Catppuccin Latte | 7,1 | **4,3** | 4,8 | |

[conta] Foram feitas para código, onde cada cor é texto num fundo só. Em interface faltam papéis: borda de
campo, texto sobre o botão, item sob o mouse. Servem de inspiração ou de tema opcional, depois de completar e
medir. Catppuccin, Nord, Gruvbox, Tokyo Night, Rosé Pine, Everforest e Radix Colors têm licença MIT
(conferida nos repositórios em 24/12/2026): dá para usar com o aviso de licença.

**Escalas completas para partir:** Radix Colors (12 passos, claro e escuro, com o uso de cada passo).
Prefira a uma paleta de framework usada sem mudar, que deixa o app com a cara de todos os outros.

## Fazer uma nova

1. Junte três a cinco imagens que tenham o clima desejado (lugar, objeto, capa), não telas de outros apps.
2. Tire **uma** matiz de fundo e **uma** de destaque, distantes uma da outra.
3. Siga a rampa do [03](03-cor.md) e copie uma entrada do `paletas.json` como molde.
4. `python3 scripts/paletas.py --arquivo minhas.json medir` até passar, com atenção aos avisos.
5. `previa`, e olhe no monitor de verdade, de dia e de noite.
