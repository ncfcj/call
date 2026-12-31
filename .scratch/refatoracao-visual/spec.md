# Refatoração visual: um visual próprio, longe do Discord

Status: ready-for-human (visual do app do Windows aplicado; falta conferir no Windows)

**Decidido pelo Nilton em 25/12/2026:** tema A corrigido ("Grafite e brasa", com o claro "Névoa e
brasa"), lista única com a chamada na barra de cima, "grupo" e "sala" na tela, Bricolage e Atkinson,
salas antes dos canais. A conversa da sala abre ao lado, "Entrar mudo" tem botão próprio e a lista de
membros começa fechada. O HTML nos perfis (seção 5) e as cores do Android ficam para depois.
Prioridade: alta (28; urgente e importante) — são decisões suas, não código, e travam a Fase 6, a `visual-dos-canais` e a `aparencia` [palpite]
Depende de: nada para decidir. Para implementar, a issue 01 da `visual-dos-canais` (tokens no
`theme.rs`) vem antes
Bloqueia: a issue 05 da `visual-dos-canais` (aplicar o tema), a `aparencia` (os temas prontos
partem daqui) e a `selecao-de-idioma` (os textos mudam de nome)

Escrita em 09/12/2026, sobre a v0.23, lendo o código (`desktop/src/chat.rs`, `main.rs`, `theme.rs`,
`web/style.css`, `server/src/routes/web.rs`), sem capturas de tela. Suposição minha, sem conferir no
código, na tela ou na documentação, está marcada com **[palpite]**. Onde há escolha, há opções com
uma recomendação: é para discutir, não para seguir de olhos fechados.

## Objetivo

O Call deixa de parecer um Discord com outra cor. Três coisas mudam juntas, porque uma sozinha não
basta para se afastar:

1. **Tema principal:** paleta, formas (raios, avatares) e ícones próprios.
2. **Ordem das funcionalidades na tela:** onde ficam servidores, canais, voz, membros e o seu
   painel.
3. **Tipografia:** fontes livres (OFL) embutidas, com papéis definidos (títulos, texto, números).

E uma quarta, exploratória: **personalização de perfis e servidores com HTML**, com um harness de
proteção contra XSS (seção própria no fim; não é design fechado).

Sem funcionalidade nova fora disso. O servidor e o `proto` só mudam se a personalização com HTML
for aprovada.

## Como esta spec se encaixa nas outras

| Spec | O que fica lá | O que fica aqui |
| --- | --- | --- |
| `visual-dos-canais` | Revisão da seção dos canais pelas regras do Hallmark: tokens no `theme.rs`, escala de espaços (4, 8, 12, 16, 24), de texto (11 a 18) e de raios (4, 8, 12), contraste, estados da linha, bloco da pessoa pronto para o vídeo, 8 cores de avatar pelo id | A paleta, as fontes e a ordem na tela que a issue 05 de lá aplica. Os nomes de tokens e as escalas de lá valem aqui; nada é redefinido |
| `aparencia` | Cada pessoa edita as próprias cores e fontes, só no computador dela | Os temas prontos de partida ("Escuro" e "Claro") passam a ser os desta spec, e a lista de fontes embutidas sai daqui |
| `perfil` | Sobre (texto puro), avatar com o pipeline seguro de imagem, estilo do nome, mini-perfil | A forma do avatar (ver "Formas") e as notas de perfil com HTML, que reaproveitam o pipeline de imagem de lá |
| `chamada-de-video` (PR 105) | Câmera no bloco de cada pessoa | Onde a chamada mora na tela (ver "Ordem") |
| Plano de MVP, Fase 6 | 6a a 6f | Esta spec é a "direção visual pensada com calma, antes da 6b" que o Plano pede |

## O que hoje é do Discord

Achado da `visual-dos-canais` (R1) confirmado no `theme.rs`: o destaque `#5865f2` (o "blurple"),
os cinzas `#1e1f22`, `#2b2d31`, `#313338`, `#383a40`, o texto `#dbdee1`, o atenuado `#949ba4`, o
verde `#23a55a` e o vermelho `#f23f43` são os valores do Discord, e o próprio arquivo diz "como no
Discord". O Plano pede "sem marcas de outras empresas".

| Elemento | Discord | Call hoje | Peso na semelhança |
| --- | --- | --- | --- |
| Paleta | Cinzas frios + blurple | Os mesmos valores | Alto |
| Coluna de servidores à esquerda, ícones redondos de 48px | Sim | Sim (quadrados com raio, 48px, 72px de largura) | Alto |
| Quatro colunas: servidores, canais, mensagens, membros | Sim | Sim (`app_view`) | Alto |
| Seu painel no pé da coluna de canais, com microfone e som | Sim | Sim | Alto |
| Painel de voz verde em cima do seu painel | Sim | Sim (`PANEL_VOICE`) | Médio |
| "CANAIS DE TEXTO" em caixa alta pequena | Sim | Sim (a `visual-dos-canais` já tira) | Médio |
| `#` antes do canal de texto | Sim | Sim (a `visual-dos-canais` troca por ícone; o `#` continua sendo o símbolo universal de canal) | Baixo |
| Palavra "servidor" | Sim | Sim | Médio, e confunde com o servidor de casa |
| Fonte | gg sans (proprietária) | A padrão do sistema (`Font::DEFAULT`) **[palpite: Segoe UI no Windows]** | Baixo, mas sem identidade |

Os três de peso alto são estrutura, não cor. Por isso a ordem na tela entra nesta spec junto do tema.

## 1. Tema principal

### Princípios (valem para qualquer opção)

- **Uma cor de destaque só, e usada pouco:** seleção, botão principal, menção. Estado (falando,
  mudo, perigo) tem as próprias cores e nunca usa o destaque.
- **Contraste conferido por teste** (o da issue 01 da `visual-dos-canais`): texto 4,5:1 em todos os
  fundos onde aparece; ícones, bordas de foco e bolinhas 3:1.
- **Fundos em quatro degraus** (`bg`, `s1`, `s2`, `s3`), do mais fundo ao realce. Os nomes dos
  tokens de hoje (`SURFACE_DARK`, `SURFACE_CARD`, `SURFACE_HIGH`...) continuam; só os valores mudam.
- **Escuro e claro desde o começo**, os dois testados, mesmo que só um seja o padrão. A `aparencia`
  parte deles.

### Opções

Contrastes calculados (WCAG 2.x) para cada cor sobre `bg` e sobre `s2`. Em todas, o texto atenuado
passa de 4,5:1 até `s2`; em `s3` (realce sob o mouse) fica perto de 4,5 e serve para texto curto.

**A. Grafite e brasa (escuro quente)** — recomendada

| Token | Cor | Contraste no `bg` / `s2` |
| --- | --- | --- |
| `bg` | `#171513` | |
| `s1` | `#1f1c19` | |
| `s2` | `#2a2622` | |
| `s3` | `#36302b` | |
| texto | `#ede6dc` | 14,7 / 12,1 |
| atenuado | `#a89f94` | 7,0 / 5,8 |
| destaque (brasa) | `#e8743b` | 6,1 / 5,0 |
| texto no destaque | `#1a0f08` (escuro, não branco) | 6,3 sobre o destaque |
| online / falando | `#5cc489` | 8,4 / 6,9 |
| perigo | `#f0675a` | 5,9 / 4,9 |
| aviso | `#e3b341` | 9,4 / 7,7 |

Cinzas puxados para o marrom, destaque laranja-terracota e texto escuro sobre o destaque. É o
oposto do Discord em temperatura (quente contra frio) e no botão principal (texto escuro contra
branco). Lembra luz baixa de sala, combina com "chamada". O claro correspondente é a opção C com a
brasa no lugar do verde-garrafa **[palpite: conferir o contraste da brasa no fundo claro; deve
precisar escurecer para algo como `#b4501f`]**.

**B. Petróleo e lima (escuro frio, vivo)**

| Token | Cor | Contraste no `bg` / `s2` |
| --- | --- | --- |
| `bg` | `#0f1a1c` | |
| `s1` | `#142326` | |
| `s2` | `#1b2e31` | |
| `s3` | `#24393d` | |
| texto | `#e3eeee` | 15,0 / 12,0 |
| atenuado | `#93a8aa` | 7,1 / 5,7 |
| destaque (lima) | `#c6f05a` | 13,5 / 10,8 |
| texto no destaque | `#152005` | 12,9 |
| online / falando | `#5fd4a0` | 9,6 / 7,7 |
| perigo | `#ff6b6b` | 6,4 / 5,1 |
| aviso | `#f2c14e` | 10,6 / 8,4 |

Fundo azul-esverdeado profundo e um destaque lima. Bem distante do Discord e com cara de
ferramenta. Risco: a lima chama muita atenção e briga com o verde de "falando"; o verde aqui foi
puxado para o menta para separar, mas os dois ainda são parentes.

**C. Papel (claro como padrão)**

| Token | Cor | Contraste no `bg` / `s2` |
| --- | --- | --- |
| `bg` | `#f4efe6` | |
| `s1` | `#ebe4d8` | |
| `s2` | `#e0d7c8` | |
| `s3` | `#d3c8b6` | |
| texto | `#1f1b16` | 14,9 / 12,0 |
| atenuado | `#5e554b` | 6,4 / 5,1 |
| destaque (verde-garrafa) | `#1f5c4a` | 6,8 / 5,5 |
| texto no destaque | `#ffffff` | 7,8 |
| online / falando | `#1e7a4c` | 4,6 / 3,7 (só bolinha e borda, 3:1) |
| perigo | `#b3261e` | 5,7 / 4,6 |
| aviso | `#8a5a00` | 5,2 / 4,2 (só ícone; texto de aviso sobre `bg`) |

Claro como padrão é a maior distância possível do Discord, que é escuro por padrão. Risco: quem joga
à noite com o Call aberto em outra tela reclama do brilho; o escuro precisa existir no primeiro dia.

**Recomendação: A como padrão, com o claro (C adaptado à brasa) já disponível.** É a que mais se
afasta sem trocar o hábito de tema escuro de quem usa app de voz, e o texto escuro no botão
principal sozinho já tira o "jeito Discord" dos botões.

### Formas

- **Avatares e ícones de servidor:** quadrado com raio de 8 (o "raio médio" da escala da
  `visual-dos-canais`), nunca círculo. O círculo é a marca mais reconhecível do Discord depois do
  blurple. A bolinha de estado (online, falando) continua redonda, por ser sinal e não identidade.
- **Falando:** hoje é uma borda verde. Proposta: a borda continua (2px, como fixado lá), e o nome na
  faixa do bloco ganha um ícone de onda pequeno, para quem não distingue o verde **[palpite: o
  ícone ajuda daltônicos; conferir com alguém]**.
- **Ícones:** um conjunto só, de traço fino (1,5px), cantos arredondados. Hoje os SVGs de `assets/`
  não têm origem registrada **[palpite: vieram de vários lugares]**. Opções: desenhar os ~30 que o
  app usa; ou adotar um conjunto livre de traço consistente (Lucide, licença ISC, ou Phosphor, MIT),
  copiando só os SVGs usados para `assets/`, com o aviso de licença ao lado, como o `digits-OFL.txt`.
  Recomendação: um conjunto livre, pelo custo.
- **Sombras e transparências:** nenhuma sombra. Profundidade só pelos degraus de fundo e linhas de
  1px. Menus e dicas usam `SURFACE_FLOAT`, como hoje. Sem animação que rode parado (meta da 4e).

## 2. Ordem das funcionalidades na tela

Hoje (`app_view`): barra de servidores (72px) | coluna de canais com o painel de voz e o seu painel
no pé | mensagens | membros. A chamada aparece em dois lugares: o painel no pé da coluna e a página
do canal de voz.

### Opções

**1. Quatro colunas, repintadas.** Mesma estrutura, só tema e fontes. Barato (só a issue 05 da
`visual-dos-canais` e o resto da 6b), mas a silhueta continua a do Discord. Não atende "o máximo
possível".

**2. Abas de servidor no topo.** Os servidores viram abas numa faixa de cima, como num navegador;
embaixo, coluna de canais | mensagens | membros. Muda a silhueta com pouco esforço. Risco: com
muitos servidores, as abas apertam ou rolam de lado. **[palpite: no uso de hoje (grupos de amigos)
cada pessoa tem poucos servidores, então funcionaria.]**

**3. Coluna única em árvore, com barra de cima.** Recomendada.

```
┌──────────────────────────────────────────────────────────────────────────┐
│ [Ir para… Ctrl+K]        ● Na chamada: Geral · 03:12  [mic][som][tela][✕] │  ← barra de cima
├───────────────┬──────────────────────────────────────────┬───────────────┤
│ Conversas     │  # geral                                 │ (gaveta,      │
│   Amigos      │  ─────────────────────────────────────── │  fechada por  │
│   Ana         │  mensagens                               │  padrão:      │
│   Bruno       │                                          │  membros,     │
│ ▾ Turma       │                                          │  perfil,      │
│   Salas       │                                          │  detalhes)    │
│    🔊 Geral   │                                          │               │
│      Ana      │                                          │               │
│   Canais      │                                          │               │
│    # geral    │                                          │               │
│ ▸ Trabalho    │  [caixa de mensagem]                     │               │
│ ＋ Novo        │                                          │               │
│ [você ▾] ⚙    │                                          │               │
└───────────────┴──────────────────────────────────────────┴───────────────┘
```

- **Coluna da esquerda, uma só:** em cima, "Conversas" (Amigos e as mensagens privadas); depois
  cada servidor como um grupo que abre e fecha, com as salas de voz e os canais dentro. Sem a barra
  de ícones de 72px. O não lido aparece no nome do grupo fechado (negrito e a contagem). O estado
  aberto ou fechado de cada grupo fica no `config.txt`.
- **Barra de cima, fina (40px):** à esquerda, "Ir para…" (`Ctrl+K`): uma busca que acha servidor,
  canal, sala, pessoa e conversa privada pelo nome, e abre. No meio ou à direita, **a chamada**: onde
  você está, há quanto tempo, e os controles (microfone, som, câmera, tela, sair), visíveis de
  qualquer página. Some fora de chamada. Isso tira o painel de voz do pé da coluna, que é a marca
  mais "Discord" depois da barra de servidores.
- **Você:** no pé da coluna fica só o seu avatar e nome, que abrem um menu (perfil, estado,
  Configurações). Microfone e som saem dali e vão para a barra de cima quando há chamada; fora dela
  não fazem falta **[palpite: hoje dá para se mutar antes de entrar; manter o atalho do teclado e a
  opção no menu cobre isso]**.
- **Gaveta da direita:** membros, mini-perfil e detalhes do canal abrem numa gaveta que fica
  fechada por padrão, com um botão no cabeçalho do canal. O meio ganha a largura que a lista de
  membros ocupa hoje. Menos coisa na tela também é menos layout por quadro.
- **Página da sala de voz:** continua sendo o lugar dos blocos (e do vídeo). A barra de cima é o
  controle remoto dela.

**4. Barra embaixo, estilo dock.** Igual à 3, com a chamada e você numa faixa embaixo da janela
inteira. Também se afasta, mas a faixa de baixo disputa espaço com a caixa de mensagem. Fica como
alternativa se a barra de cima não agradar.

**Recomendação: a 3.** É a única que muda os três elementos de peso alto da tabela (coluna de
servidores, quatro colunas, seu painel no pé). A 2 é o plano B mais barato.

### Ordem dentro de um servidor

- **Salas de voz antes dos canais de texto.** O Call nasceu para a voz, e quem abre o app quer ver
  quem está na sala **[palpite sobre o uso; perguntar a quem usa]**. O Discord põe texto antes.
- Dentro de cada seção, a ordem continua a de criação (a ordenação manual fica fora).

### Vocabulário (decisão sua)

| Hoje | Proposta | Por quê |
| --- | --- | --- |
| Servidor | **Grupo** | "Servidor" já é o computador de casa (`callserver.com.br`), e é a palavra do Discord |
| Canal de voz | **Sala** | Mais natural em português, e diferente do Discord |
| Canal de texto | Canal | O `#` continua |
| Mensagens diretas | Conversas | |

Trocar só textos da tela, não nomes no código, no banco nem no `proto` (lá continua `guild`,
`channel`). Se a `selecao-de-idioma` vier antes, a troca é no pacote pt-BR.

## 3. Tipografia

Regras do Plano: só fontes livres (OFL) embutidas no app. Hoje o app usa a fonte do sistema e uma
fonte de algarismos da família Noto (`digits.ttf`).

### Papéis

- **Títulos:** nome do grupo, do canal, títulos de diálogo, cabeçalhos de seção.
- **Texto:** mensagens, listas, botões, campos. É a que mais importa: lida o dia inteiro, em 13 e 14.
- **Números e código:** relógio da chamada, contadores, códigos de convite, trechos de código.

### Opções

| | Títulos | Texto | Números e código | Caráter |
| --- | --- | --- | --- | --- |
| **A** (recomendada) | Bricolage Grotesque | Atkinson Hyperlegible Next | Atkinson Hyperlegible Mono | Títulos com personalidade; texto feito para legibilidade (letras que não se confundem: I, l, 1) |
| **B** | Space Grotesk | IBM Plex Sans | IBM Plex Mono | Técnico, sóbrio, família coerente |
| **C** | Fraunces (serifada) | Source Sans 3 | Source Code Pro | Editorial e quente; combina com o tema A, mas serifada em título de app é o mais arriscado |

Licenças: Atkinson Hyperlegible Next e Mono, IBM Plex, Source Sans 3 e Source Code Pro são OFL
(conferido na página de cada família). Bricolage Grotesque, Space Grotesk e Fraunces estão no Google
Fonts, que só aceita licenças livres **[palpite: OFL; conferir o arquivo de licença antes de
embutir]**.

**Recomendação: A.** O texto pesa mais que o título: a Atkinson foi feita para leitura difícil, o
que ajuda na mensagem rápida durante o jogo, e é visualmente bem diferente da gg sans. A Bricolage
dá identidade só onde aparece pouco.

### Como embutir

- **Arquivos estáticos, não variáveis:** só os pesos usados (texto regular e negrito, títulos
  semibold, mono regular): 4 ou 5 arquivos. **[palpite: o `cosmic-text` do iced 0.14 tem suporte
  limitado a eixos de fonte variável; com estáticos não há dúvida.]**
- **Subconjunto Latin-1 mais o que o português e os nomes de gente pedem** (Latin Extended-A), para
  o instalador não crescer muito. Emoji e outros alfabetos caem na fonte do sistema.
  **[palpite: ~60 a 120 KB por arquivo com subconjunto; medir o instalador antes e depois.]**
- Carregar no início (`iced::application(...).font(bytes)`) e trocar o `Font::DEFAULT` e o
  `chat::bold()` por tokens `FONT_TEXT`, `FONT_TEXT_BOLD`, `FONT_TITLE`, `FONT_MONO` no `theme.rs`.
- A escala de tamanhos é a da `visual-dos-canais` (11 a 18). A Atkinson tem a altura de x maior que
  a Segoe **[palpite]**; se o texto parecer grande demais, o ajuste é na escala inteira, uma vez.
- O `digits.ttf` (algarismos, entrou com as não lidas na v0.14.0, para o número no ícone) pode
  sair se a fonte nova de números servir no mesmo lugar **[palpite]**.

## 4. Telas fora do chat

Para nada ficar no visual antigo:

- **Login e cadastro:** coluna estreita no centro, título na fonte de títulos, fundo `bg`, sem
  imagem.
- **Configurações:** já é um diálogo com abas; ganha as cores e as fontes. As abas novas da
  `aparencia` e da `perfil` entram no mesmo molde.
- **Diálogos, menus, dicas e avisos:** raio 12 nos diálogos, 8 nos menus, 4 nas dicas (escala de
  lá). O aviso verde (`TOAST_BG`) e o vermelho passam a usar as cores de estado do tema.
- **Novidades da versão e atualização:** o rótulo "NOVIDADES" em caixa alta sai (gate 67, como nos
  canais).
- **Web (congelada):** não entra. Quando descongelar, os tokens viram variáveis CSS no
  `web/style.css`, com os mesmos nomes.

## 5. Personalização de perfis e servidores com HTML (notas exploratórias)

**Descartada pelo Nilton em 31/12/2026.**

Não é design fechado: são as possibilidades e o que a proteção precisa garantir, para decidir se
vale. Nada disto entra antes de `perfil` (pipeline de imagem) e `imagens-no-chat` (armazenamento).

### O que seria personalizável

- **Perfil:** um bloco "sobre" rico (títulos, negrito, listas, links, uma imagem de capa), além do
  sobre em texto puro da `perfil`.
- **Grupo (servidor):** uma página de entrada, que aparece ao entrar pela primeira vez e num item
  "Sobre o grupo": regras, links, imagem de capa, cores de destaque do grupo.

### O problema

O desktop é iced nativo: não há navegador dentro dele, então não existe "renderizar HTML". A web é
um navegador de verdade, e lá HTML de outra pessoa é o caminho clássico de XSS (roubo do cookie de
sessão, ações em nome de quem vê). O mesmo conteúdo precisa ser seguro nos dois, e os riscos de cada
um são diferentes.

### Opções de formato

| | Como | Desktop | Web | Risco | Custo |
| --- | --- | --- | --- | --- | --- |
| **H1** (recomendada) | A pessoa escreve num subconjunto de HTML; o **servidor** analisa, valida e guarda uma **árvore de documento** (JSON com tipos fixos), nunca o HTML. Os clients desenham a árvore: widgets do iced no desktop, componentes do Leptos na web | `rich_text`, `column`, `image` do iced | Componentes do Leptos, texto sempre escapado, sem `inner_html` | Baixo: nenhum renderizador recebe HTML | Médio |
| **H2** | Igual à H1, mas a entrada é Markdown restrito (`pulldown-cmark` com HTML desligado) | Igual | Igual | Baixo | Menor: o Markdown já é limitado |
| **H3** | HTML e CSS livres, desenhados num ambiente isolado: `iframe` com `sandbox` e outra origem na web; um WebView (WebView2, via `wry`) no desktop | WebView novo dentro do iced | `iframe sandbox` sem `allow-scripts` | Alto: o isolamento vira a única barreira, e o WebView no desktop é uma superfície de ataque nova | Alto, e mais memória por perfil aberto |

**Recomendação: H1, com a H2 como segunda porta de entrada depois.** O pedido é HTML, e a H1 aceita
HTML como forma de escrever, mas o que circula e é guardado é a árvore. Assim o XSS não é "filtrado":
ele não tem por onde passar, porque nenhum client interpreta HTML vindo do servidor. A H3 fica
descartada para o desktop (custo e superfície); na web, só se um dia o HTML livre for mesmo
necessário.

### O subconjunto (H1)

**Permitido**, e mais nada:

- Blocos: `p`, `h1` a `h3`, `ul`, `ol`, `li`, `blockquote`, `pre`, `hr`, `br`.
- Trechos: `strong`/`b`, `em`/`i`, `u`, `s`, `code`, `span`.
- `a href`: só `https://` (e `http://`, mostrando aviso). O destino real aparece na dica e num
  "Abrir este link?" com o domínio em destaque e em punycode quando tiver caracteres de fora do ASCII.
- `img`: só imagens enviadas ao próprio servidor pelo pipeline da `perfil` (decodificada e
  regravada), referenciadas por id (`src="call:img/<id>"`). Nunca uma URL de fora (pixel de
  rastreamento, IP de quem vê vazando).
- Estilo: nada de `style` livre. Atributos próprios com valores de lista: `data-cor` (um token do
  tema, ou `#rrggbb` com o mesmo ajuste de contraste do estilo do nome da `perfil`), `data-alinhar`
  (esquerda, centro, direita), `data-fonte` (a lista de fontes embutidas).

**Recusado sempre:** `script`, `style`, `iframe`, `object`, `embed`, `svg`, `math`, `form`,
`input`, `button`, `link`, `meta`, `base`, `template`, comentários, qualquer atributo `on*`, URLs
`javascript:`, `data:`, `vbscript:`, `file:` e protocolos próprios, CSS com `url()`, `position`,
`z-index`, animações.

**Limites:** entrada até 8 KB; árvore com até 500 nós e 8 níveis; até 4 imagens; texto sem os
caracteres de direção bidi e de largura zero em excesso (as mesmas regras do sobre da `perfil`).

### Ameaças e respostas

| Ameaça | Onde | Resposta |
| --- | --- | --- |
| XSS guardado (script, evento, `javascript:`) | Web | A árvore não tem tipo para script nem evento; a web desenha por componentes. Defesa extra: a CSP de hoje (`script-src 'self'`, sem `unsafe-inline`) e Trusted Types (`require-trusted-types-for 'script'`), que faz qualquer `inner_html` esquecido falhar em vez de executar **[palpite: o Leptos e o SDK do LiveKit funcionam com Trusted Types; testar]** |
| mXSS (o HTML muda de sentido ao ser reanalisado) | Web | Não se guarda nem se reemite HTML: a análise acontece uma vez, no servidor, e vira árvore |
| Imitar a interface (um falso "Sua sessão expirou, digite a senha", um falso aviso do sistema) | Os dois | O conteúdo fica sempre numa moldura com o nome de quem escreveu, sem sair dela, sem campos de formulário e sem as cores reservadas ao estado do app |
| Rastreamento e vazamento de IP | Os dois | Só imagens do próprio servidor; links só abrem com confirmação |
| Abrir um protocolo perigoso pelo sistema (o caso do `ms-msdt:` no Windows) | Desktop | O app só repassa ao sistema URLs `https`/`http` já validadas; o resto é recusado antes de chamar o abridor. Teste de unidade |
| Travar quem vê (aninhamento profundo, texto gigante, palavra sem quebra) | Os dois | Limites acima, validados no servidor; o desenho corta o que passar do tamanho da moldura |
| Texto invisível ou ilegível de propósito | Os dois | Cor só por token ou com ajuste de contraste |
| Bug no analisador (pânico, laço) | Servidor | Fuzzing (abaixo); o analisador roda com limite de tempo e tamanho |

### O harness de proteção

Um crate novo (`crates/rico` **[palpite de nome]**) com `analisar(html) -> Result<Documento, Erro>`
e o tipo `Documento`, usado pelo servidor (que é quem grava) e pelos dois clients (que só desenham).
Em volta dele:

1. **Corpus de ataques como testes:** os exemplos do OWASP XSS Filter Evasion Cheat Sheet, do
   PortSwigger XSS cheat sheet e do html5sec.org, guardados em `crates/rico/testdata/`. Cada um
   precisa ou ser recusado ou virar uma árvore sem nada perigoso.
2. **Invariantes conferidas em todo teste:** nenhum nó fora da lista; nenhuma URL fora de
   `https`/`http`/`call:img`; nenhuma imagem externa; limites respeitados.
3. **Testes de propriedade** (`proptest`): HTML gerado ao acaso; `analisar` nunca entra em pânico, e
   `analisar(emitir(doc)) == doc` (ida e volta estável).
4. **Fuzzing** (`cargo-fuzz`) do `analisar`, no agendamento semanal do CI (o `schedule` de segunda do
   `ci.yml`, que já roda o `mutation`).
5. **Teste da web de ponta a ponta** (Playwright): o client de verdade mostra cada exemplo do corpus;
   o teste falha se abrir um `alert`, se uma variável-armadilha (`window.__xss`) for definida, se
   houver pedido de rede fora da origem, ou se o console registrar violação da CSP.
6. **O servidor sempre revalida:** a validação no client é só para avisar cedo. Uma versão no
   `Documento` (`v: 1`) deixa mudar as regras sem reinterpretar o que já foi gravado.
7. **Dependências:** se o analisador usar `html5ever` ou `ammonia`, o `cargo-deny` que já roda
   acompanha os avisos de segurança deles, e a versão fica presa no `Cargo.lock`.
8. **Relatório da CSP** (`report-to`) para o servidor registrar violações no log, se a web voltar.

### Moderação

Dono e moderadores do grupo editam ou limpam a página do grupo (cargos da `governanca`). Perfil
segue as regras do sobre da `perfil`. Denúncia fica fora.

### O que precisa ser decidido antes

- Se vale a pena (o sobre em texto puro da `perfil` pode bastar).
- H1 ou H2 como primeira entrada.
- Se a página do grupo aparece sozinha ao entrar, ou só por clique.

Se for aprovado, vira uma spec própria (`.scratch/personalizacao-html/`) com as issues.

## Fora do escopo

- Tema editável pela pessoa (`aparencia`), avatar com imagem (`perfil`).
- Animações e transições (6f).
- Ordenação manual de canais e de grupos.
- Logotipo e ícone do instalador **[palpite: o `icon.ico` atual pode precisar acompanhar o tema;
  fica para uma issue pequena depois]**.
- A web, enquanto congelada.

## Pontos de atenção

- **É a maior mudança de tela desde a Fase 4.** Por isso vai em issues pequenas, cada uma com
  capturas de antes e depois (o molde dos scripts `teste-desktop-ui-*.ps1` da Fase 6), e a ordem
  na tela vem depois do tema, para dar para voltar atrás em uma sem a outra.
- **Hábito de quem já usa:** a coluna em árvore muda onde as coisas estão. Uma nota nas Novidades da
  versão mostra onde foi parar cada coisa.
- **CPU parada (4e):** fontes embutidas não custam nada parado; a gaveta fechada por padrão diminui
  o layout. Medir antes e depois, como sempre.
- **Tamanho do instalador:** as fontes somam algumas centenas de KB. Medir.
- **`chat.rs` com 6,6 mil linhas:** a coluna em árvore é uma boa hora de tirar a coluna e a barra de
  cima para módulos próprios (`sidebar.rs`, `topbar.rs`), sem mudar comportamento no mesmo commit.

## Plano de testes

- **Unidade:** o teste de contraste da `visual-dos-canais` roda nos dois temas (escuro e claro);
  estado aberto ou fechado dos grupos grava e lê do `config.txt`; o "Ir para…" acha por prefixo e
  sem acento ("voce" acha "Você"); o abridor de links recusa o que não for `https`/`http`.
- **Script `scripts/teste-desktop-ui-refatoracao.ps1`:** capturas de todas as telas do inventário
  (6a) nos dois temas; navegação só pelo teclado com o `Ctrl+K`; chamada com 1, 2 e 5 pessoas com a
  barra de cima; janela em 1280x720 e em tela grande.
- **Regressão:** os scripts das Fases 4 e 5 e a medição da 4e.
- **HTML (se aprovado):** o harness da seção 5.

## Muda o que já existe

- `theme.rs`: os valores das cores (os nomes ficam), fontes, formas.
- `chat.rs`: `app_view`, `guild_bar` (sai), `channel_sidebar` (vira a árvore), `voice_panel` (vai
  para a barra de cima), `member_list` (vira gaveta); textos "servidor"/"canal de voz", se aprovado.
- `main.rs`: carregar as fontes; login e Novidades.
- `assets/`: fontes com as licenças, conjunto de ícones.
- `settings.rs`: estado dos grupos abertos.
- Versão: MINOR por issue de estrutura (03 a 05), PATCH nas outras **[palpite]**.

## Proposta de issues (depois das decisões)

1. **Decisões e ADR:** tema, ordem, fontes e vocabulário escolhidos, registrados em
   `docs/adr/0004-direcao-visual.md`. Sem código.
2. **Fontes e paleta nos tokens:** as fontes embutidas e os valores novos nos tokens da
   `visual-dos-canais` 01; cobre a 05 de lá e o resto do app (login, diálogos, Configurações,
   Novidades). A silhueta ainda é a de hoje. Temas escuro e claro.
3. **Formas e ícones:** avatares e grupos com raio 8, conjunto de ícones único.
4. **Coluna em árvore:** Conversas e grupos que abrem e fecham, salas antes de canais, sem a barra de
   72px; módulo `sidebar.rs`.
5. **Barra de cima e você:** a chamada e os controles em cima, o seu menu no pé da coluna;
   `voice_panel` sai do pé.
6. **Gaveta da direita:** membros e detalhes, fechada por padrão.
7. **Ir para (`Ctrl+K`).**
8. **Vocabulário:** grupo, sala, conversas (se aprovado).

A personalização com HTML vira uma spec à parte, se aprovada (seção 5).

## Perguntas para o Nilton

1. Tema: A (grafite e brasa), B (petróleo e lima) ou C (papel, claro)? Recomendo A, com claro
   disponível.
2. Ordem na tela: 1, 2, 3 ou 4? Recomendo 3 (coluna em árvore e barra de cima).
3. Fontes: A, B ou C? Recomendo A (Bricolage + Atkinson).
4. Trocar "servidor" por "grupo" e "canal de voz" por "sala"?
5. Salas de voz antes dos canais de texto?
6. A personalização com HTML vale a pena agora, ou fica para depois da `perfil`?
