# Visual dos canais de texto e de voz

Status: resolved (entregue com o visual novo, v0.32.0)
Prioridade: alta (29; urgente e importante) para a issue 2 da proposta (contraste e textos: texto que hoje reprova no contraste, pequena e sem depender da paleta); média (29; importante, não urgente) para o resto, depois das escolhas do 28 [palpite]
Depende de: a spec da refatoração visual do app inteiro (tema, paleta, fontes e ordem das
funcionalidades), só para a issue 05. As issues 01 a 04 não dependem dela. Combina com `aparencia` (a issue 01 daqui é a base da 01 de lá) e com
`chamada-de-video` (o bloco da chamada já nasce pronto para o vídeo).
Bloqueia: nada

Escrita em 09/12/2026, sobre a v0.23. A revisão seguiu as regras de auditoria do Hallmark
(`nutlope/hallmark`, `audit`: os "gates" de `references/gates.md`), adaptadas a um app iced: o que
é só de página web (hero, rodapé, `vh`, CSS) ficou de fora. O que é suposição minha, sem conferir
no código, na tela ou na documentação, está marcado com **[palpite]**. A revisão foi feita lendo o
código, sem capturas de tela; a issue 01 tira as capturas de antes, e o que depende de olhar a tela
fica marcado.

## Objetivo

A coluna dos canais, a página de um canal de texto e a página de um canal de voz ficam com um
visual próprio e consistente: cores e medidas num lugar só, ícones no lugar de símbolos de texto,
contraste que passa em todo texto, e o bloco de cada pessoa na chamada pronto para receber a câmera.

Sem funcionalidade nova. Nada muda no servidor nem no `proto`.

## Onde

- `desktop/src/chat.rs`: `channel_sidebar`, `voice_member`, `voice_panel`, `message_pane`,
  `conversation`, `voice_page`, `stage`, `call_controls`, `heading`, `avatar_sized`, `tip`.
- `desktop/src/theme.rs`: as cores e, novo, as medidas.
- Fora: a barra de servidores, Amigos, as Configurações e os diálogos. Só herdam o que é
  compartilhado (`heading`, `tip`, as cores dos botões).

## A revisão (achados por nível)

Os níveis são os do Hallmark: **Piso** não pode ficar; **Reflexo** é um vício comum, que se corrige
ou se mantém com motivo escrito; **Acabamento** é detalhe, que nunca bloqueia.

### Piso

| # | Gate | O que está | Onde | Correção |
| --- | --- | --- | --- | --- |
| P1 | 40 (contraste) | Texto branco no botão verde: 3,18:1 (`#23a55a`). "Entrar na chamada" (13px) precisa de 4,5:1 | `voice_page`, `theme::success_button` | Verde do botão mais escuro, `#1a7f45` (5,04:1). O `ONLINE` das bolinhas fica como está |
| P2 | 40 | Texto branco no botão vermelho: 3,77:1 (`#f23f43`), em botões com texto (menus, confirmar) | `theme::danger_button` | Vermelho do botão `#d22d39` (5,03:1); o `DANGER` do texto de aviso fica |
| P3 | 40 | O selo "dono"/"moderador": cinza `MUTED` em `SURFACE_HIGH`, 4,05:1 a 11px. O mesmo cinza num canal sob o mouse | `pill`, linhas da coluna | `MUTED` para `#a3a9b2` (5,34:1 no fundo do chat, 4,8:1 no realce) |
| P4 | 40 (ícone, 3:1) | A engrenagem é preta no botão cinza, o único ícone preto do app: ~2,6:1 **[palpite: a cor do `button::secondary` do iced]** | `guild_bar` | Branca, como os outros. Fora da seção, mas é uma linha |
| P5 | 67 (caixa alta pequena) | "CANAIS DE TEXTO", "CANAIS DE VOZ", "ONLINE — 3", "MENSAGENS DIRETAS": 12px em maiúsculas | `heading` | "Canais de texto", em negrito, 13px, a cor do texto atenuada. Muda junto em Amigos e na lista de membros |
| P6 | 19 (travessão) | "ONLINE — 3" | `member_list` | "Online" e o número à direita, atenuado |
| P7 | 63 (ponto decorativo) | O "•" depois do nome do canal não lido | `channel_sidebar` | Não lido = nome em negrito e na cor cheia do texto; lido = atenuado (ver "Coluna") |
| P8 | 48 e 7a (cor solta) | 37 usos de `Color::WHITE`/`BLACK` e um branco a 6% de alfa direto no `chat.rs` | `chat.rs` todo | Tokens no `theme.rs` (`TEXT_ON_FILL`, `TILE_EDGE`...) e nenhuma cor literal fora dele |

Fica de fora, com motivo: **26a (anel de foco)**. Os botões do iced 0.14 não recebem foco pelo Tab
**[palpite]**; só as caixas de texto. É assunto da 6d (teclado e foco), não do visual.

### Reflexo

| # | Gate | O que está | Correção |
| --- | --- | --- | --- |
| R1 | 74 (paleta de marca alheia) | O destaque `#5865f2` e quase todos os cinzas são os do Discord (o `theme.rs` diz "como no Discord"). O Plano pede "sem marcas de outras empresas" | Paleta própria, decidida na spec da refatoração visual (ver "Direção"). Aqui, só os tokens que a recebem |
| R2 | 24 (espaço fora da escala) | Espaços de 2, 4, 5, 6, 7, 8, 10, 12, 14, 16 e 24 px | Escala `4, 8, 12, 16, 24` no `theme.rs` (`SPACE_1` a `SPACE_5`); 2 e 6 só como ajuste ótico, com comentário |
| R3 | 75 (texto que força a vista) | "AO VIVO" com 10px | 11px, o mínimo para rótulo |
| R4 | 30 (símbolo no lugar de ícone) | `#` antes do canal de texto e `>` antes do de voz; `+` em texto para criar canal | Ícones SVG (`hash.svg`, `speaker.svg` novos; `plus.svg` já existe). Os ícones do app são todos de um mesmo traço **[palpite: conferir a origem dos SVGs de `assets/`]** |
| R5 | 3 e F5 (ícone em moeda colorida) | Na faixa da chamada, cada controle é um quadrado de cor cheia: cinza, verde, vermelho, lado a lado | Controles neutros (`SURFACE_HIGH`); a cor só para estado: vermelho no mudo e no desligar, destaque no compartilhar ligado |
| R6 | 11 (um sinal só) | Dois estilos de dica do mouse: `tip` (escuro, com borda) e `container::rounded_box` nos canais | Todas pelo `tip` |
| R7 | 25 (linha longa) | Numa janela larga, a mensagem corre a largura toda (bem mais que 75 caracteres) | **Mantido, com motivo:** chat é leitura de linhas curtas e o padrão de apps de chat é a largura toda. Sem limite |

### Acabamento

- **F4 (dois botões cheios lado a lado):** no painel de voz embaixo da coluna, compartilhar (verde)
  e desligar (vermelho). Com o R5, o compartilhar fica neutro.
- **Bolinha vazia:** na coluna, quem está na voz é um círculo `SURFACE_HIGH` sobre `SURFACE_CARD`,
  1,21:1, quase invisível. Vira o avatar pequeno com as iniciais (ver "Coluna").
- **Separadores:** o cabeçalho do canal ("# geral") não tem linha embaixo, e as mensagens começam
  logo abaixo **[palpite: olhar na captura]**. Uma linha `DIVIDER` de 1px separa.
- **Caixa de mensagem:** usa o estilo padrão do iced, não o `field_style` das outras caixas
  **[palpite: diferença visível só na captura]**.

## Direção

O tema, a paleta, as fontes e a ordem das funcionalidades na tela saem da spec maior da
refatoração visual do app inteiro, que quer afastar o visual do Discord ao máximo. Esta spec não
decide nada disso: ela arruma a seção dos canais por dentro (tokens, contraste, estados, ícones e o
formato do bloco da pessoa), e as cores e fontes novas entram depois, pelos tokens, sem mexer de
novo no `chat.rs`.

A spec maior é `.scratch/refatoracao-visual/spec.md`. Onde ela decidir a forma do avatar (ela
propõe quadrado com raio 8) ou a ordem das seções na coluna (ela propõe as salas de voz antes dos
canais de texto), vale a dela; esta spec descreve o conteúdo de cada linha e de cada bloco, não a
ordem nem a forma.

O que esta spec fixa, por ser estrutura e não estilo:

- **Escala de texto** (tamanhos, não a fonte): 11 (selos), 12 (hora, estado), 13 (cabeçalhos de
  seção, dicas), 14 (canais, nomes na voz, mensagens), 16 (título da chamada), 18 (nome do servidor
  e do canal). A spec maior pode trocar os números; os nomes dos tokens ficam.
- **Raios:** 4 (selos, dicas), 8 (linhas, blocos, menus), 12 (diálogos), pelo mesmo caminho.
- **Correções de contraste** (P1 a P3): valem para as cores de hoje. Com a paleta nova, o teste de
  contraste da issue 01 confere as cores que vierem.

## Coluna dos canais

- **Cabeçalho do servidor:** o nome (18, negrito) e, para quem convida, o botão "Convite" vira um
  ícone (`person-plus.svg`) com a dica "Convidar pessoas".
- **Seções:** "Canais de texto" e "Canais de voz" (P5). Para o dono, um `+` no fim da linha da seção
  cria um canal daquele tipo, num diálogo pequeno com o nome. O formulário que hoje fica no pé da
  lista (caixa, "voz", "+") sai.
- **Linha de canal:** altura fixa de 32px, ícone de 16px e o nome. Quatro estados:
  - normal: nome atenuado;
  - mouse em cima: fundo `SURFACE_HIGH`;
  - aberto: fundo `SURFACE_HIGH` e nome na cor cheia;
  - não lido: nome em negrito e na cor cheia, sem o "•" (P7).
- **Canal de voz:** o botão de abrir o chat sem entrar aparece só com o mouse em cima da linha (ou
  com o canal aberto), para a lista não ficar com um botão por canal **[palpite: o `hover` do iced
  0.14 ou um `mouse_area` com estado]**. Quem está na chamada aparece embaixo, recuado:
  - avatar de 20px com as iniciais e a cor da pessoa (ver "Bloco da pessoa"), com o anel verde
    quando fala;
  - o nome (14), atenuado se estiver mudo ou sem som;
  - à direita, ícones pequenos (`mic-off.svg`, `headset-off.svg`) no lugar das palavras "mudo" e
    "sem som", com dica; depois a câmera (da `chamada-de-video`) e o "AO VIVO", nesta ordem.
- **Painel de voz e o seu painel** (pé da coluna): ficam como estão, com o R5 nos botões.

## Página do canal de texto

- **Cabeçalho:** ícone `#` (SVG) e o nome (18, negrito), linha `DIVIDER` embaixo.
- **Mensagens:** no começo de cada grupo, avatar de 32px com as iniciais e a cor da pessoa, à
  esquerda do nome e da hora; as linhas seguintes alinham com o texto, não com o avatar. O avatar
  com imagem da `perfil` entra no mesmo lugar depois.
- **Canal vazio:** "Este é o começo de #nome." no lugar da lista vazia (6e).
- **Caixa de mensagem:** o `field_style` de sempre, altura igual à das outras caixas.

## Página do canal de voz

### Bloco da pessoa (a base do vídeo)

O bloco ganha um formato fixo, que a `chamada-de-video` só preenche:

- **Área de conteúdo:** o avatar grande (como hoje) ou, com a câmera ligada, o vídeo, preenchendo o
  bloco. A sua tela no ar continua como prévia no seu bloco.
- **Faixa do nome:** no canto de baixo à esquerda, por cima do conteúdo, numa etiqueta escura
  (`SURFACE_FLOAT` a 80%): o nome (13), os ícones de mudo e sem som (hoje o bloco não mostra) e o
  "AO VIVO". Fica no mesmo lugar com avatar ou com vídeo, para nada pular quando a câmera liga.
- **Falando:** borda verde de 2px, como hoje. A borda parada passa a ter sempre 2px (transparente
  ou `TILE_EDGE`) para o conteúdo não mexer 1px quando a pessoa começa a falar
  **[palpite: conferir se o iced desconta a borda do conteúdo]**.
- **Cor da pessoa:** o avatar sem imagem ganha uma cor de uma lista fixa de 8, escolhida pelo id da
  pessoa (sempre a mesma em todo lugar). Todas com 4,5:1 ou mais com as iniciais brancas. Ajuda a
  achar alguém no meio de vários blocos cinza iguais. O fundo do bloco continua `SURFACE_CARD`.

### Faixa da chamada

- **Título:** ícone e nome do canal (16, negrito), como hoje.
- **Controles:** R5. Ordem: microfone, som, câmera (quando existir), compartilhar, opções de
  assistir, e o desligar separado por 16px dos outros. Cada um com a dica e, onde houver, o atalho
  (6d).
- **Fora da chamada:** o "Entrar na chamada" com o verde novo (P1).

## Fora do escopo

- Tema, paleta, fontes novas e a ordem das funcionalidades na tela (spec da refatoração visual).
- Tema claro, temas editáveis e fontes escolhidas pela pessoa (`aparencia`).
- Avatar com imagem e estilo do nome (`perfil`).
- Foco e Tab nos botões (6d).
- Animações (6f), redimensionar a janela e larguras das colunas (6c).
- A barra de servidores, Amigos, Configurações e diálogos, além do que herdam.
- A web, congelada.

## Pontos de atenção

- **Muitas linhas tocadas no `chat.rs`.** Por isso a issue 01 só troca cores e medidas por tokens,
  sem mudar nada na tela; as outras vêm por cima.
- **CPU parada:** nada aqui anima. O estado de mouse em cima do canal de voz não pode redesenhar a
  janela sem motivo (a meta da 4e). Medir a CPU parada antes e depois.
- **Cor da pessoa pelo id:** a função tem que ser estável entre versões (um teste com ids fixos), ou
  as cores das pessoas trocam a cada atualização.
- **Contraste:** um teste de unidade calcula o contraste dos pares de cor do `theme.rs` (texto sobre
  cada fundo, branco sobre cada botão e cada cor de avatar) e falha abaixo do mínimo. Serve depois à
  `aparencia`, que precisa do mesmo cálculo.

## Plano de testes

- **Unidade:**
  - contraste dos pares do tema (P1 a P3 e as 8 cores de avatar);
  - a cor da pessoa é a mesma para o mesmo id e se espalha pelas 8 com ids variados;
  - os testes de `tile_size` continuam passando.
- **Script `scripts/teste-desktop-ui-canais.ps1`** (no molde da Fase 6): capturas antes e depois da
  coluna com canais lidos, não lidos, aberto e com gente na voz; do canal de texto vazio e cheio; da
  chamada com 1, 2 e 5 pessoas, falando, mudo e transmitindo; e da janela em 1280x720.
- **Medição da 4e:** CPU parada e numa chamada, sem piorar.

## Muda o que já existe

- `theme.rs`: as cores de P1 a P3, os tokens, a escala de espaços e de texto.
- `chat.rs`: os itens acima. Os cabeçalhos de seção mudam também em Amigos e na lista de membros.
- `assets/`: `hash.svg` e `speaker.svg` novos.
- Versão: PATCH por issue, ou MINOR no fim **[palpite: como as outras de ajuste visual]**.

## Proposta de issues

1. **Tokens e capturas de antes:** as capturas do script; todas as cores e medidas do `chat.rs` na
   seção dos canais viram constantes do `theme.rs` (P8, R2), sem mudar nada na tela; o teste de
   contraste. É a mesma base da issue 01 da `aparencia`, que depois só torna o tema editável.
2. **Contraste e textos:** P1 a P7 e R3. Pequena e visível; pode vir antes da direção de cor.
3. **Coluna dos canais:** ícones, estados da linha, seções com `+`, pessoas na voz com avatar e
   ícones, dicas unificadas (R4, R6).
4. **Canal de texto e bloco da pessoa:** cabeçalho, avatar nas mensagens, canal vazio, o bloco com a
   faixa do nome e a cor da pessoa, os controles neutros (R5).
5. **Aplicar o tema novo na seção (R1):** a paleta e as fontes que a spec da refatoração visual
   decidir, trocadas nos tokens da issue 01, com as capturas de depois.
