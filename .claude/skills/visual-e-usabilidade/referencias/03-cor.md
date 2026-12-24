# 03. Cor

## Papéis, não cores

Não escolha "um azul". Escolha o que a cor **faz**. Nomes por papel deixam trocar o tema sem tocar na tela:

| Papel (nome em `paletas.json`) | Uso |
|---|---|
| `fundo`, `painel`, `elevado`, `realce` | quatro degraus de superfície, do fundo ao item sob o mouse |
| `flutuante` | menu, dica e diálogo |
| `divisoria` | linha de enfeite entre áreas; não precisa de contraste |
| `borda_campo` | borda que diz "isto é um campo": 3:1 |
| `texto`, `atenuado` | leitura e apoio; os dois precisam de 4,5:1 |
| `destaque`, `sobre_destaque` | botão principal e o texto dentro dele |
| `destaque_texto` | link e texto na cor da marca. Raramente é a mesma cor do botão |
| `foco` | anel do teclado |
| `falando`, `aviso`, `perigo` | estados. Nunca usados como enfeite |
| `perigo_cheio`, `sobre_perigo` | botão destrutivo |

**Superfície e texto andam em par.** Toda cor de fundo que leva texto tem a sua `sobre_…`. O erro
clássico é supor que branco serve em qualquer botão: num laranja `#e8743b`, branco dá 3,00:1 e o quase
preto `#1a0f08` dá 6,27:1. [conta]

**Área:** muito neutro, pouco destaque. A regra "60, 30, 10" é um ponto de partida, sem estudo por trás.
[prática] O destaque marca ação principal, seleção e contagem, e só.

## Contraste

`(L1 + 0,05) / (L2 + 0,05)`, com L a luminância relativa. [norma: WCAG 2.2]

- Texto 4,5:1. Texto grande (24 px, ou 18,5 px em negrito) 3:1. AAA: 7:1 e 4,5:1.
- Ícone necessário, anel de foco e contorno que identifica o controle: 3:1.
- Isentos: controle desabilitado, enfeite e logotipo. "Isento" não quer dizer bom: um botão desabilitado
  ilegível esconde o que falta fazer.
- **Não se arredonda:** 4,499 reprova.
- Meça no **pior fundo**: o item sob o mouse e o selecionado, não só no fundo da tela.
- Meça a cor **final**: transparência muda o resultado.
- Texto sobre vídeo ou imagem: ponha uma faixa opaca ou quase, porque o fundo não é conhecido.

**E a APCA?** É outra fórmula, que tenta seguir melhor a percepção, sobretudo no escuro. Foi retirada do
rascunho da WCAG 3 em julho de 2023, e o rascunho de abril de 2026 diz que o algoritmo ainda não foi
definido. [norma, via Roselli, 2026] Use como segunda opinião; a que vale é a WCAG 2.2.

**Onde a fórmula atual erra:** em fundo muito escuro, ela é generosa com texto cinza. Se passar de 4,5 por
pouco num texto pequeno e fino, suba mais.

## OKLCH: mexer em cor sem surpresa

No HSL, amarelo e azul com a mesma "luminosidade" têm brilhos muito diferentes. O OKLCH separa
**L** (claridade percebida, 0 a 1), **C** (croma, a força da cor) e **H** (matiz, em graus), e o matiz do
azul não vira roxo ao clarear. [produto: Ottosson, 2020] O iced já gera as variações do tema dele nesse
espaço ([11](11-iced.md)), e a Linear trocou o HSL pelo LCH pelo mesmo motivo. [produto]

Limites: foi ajustado com dados de um modelo de cor, em condições normais de luz, não para HDR; e nem todo
L e C cabem no sRGB. Ao sair do sRGB, reduza o croma e mantenha L e H.

### Montar uma rampa

1. **Matiz da casa.** Um só, para todos os neutros. Croma de 0,005 a 0,02: quase cinza, mas da família.
2. **Superfícies.** Escuro, com L perto de 0,20, 0,23, 0,27 e 0,32. Claro, 0,965, 0,935, 0,90 e 0,86.
   `python3 scripts/paletas.py rampa 60 0.012` faz isso.
3. **Texto.** L perto de 0,92 no escuro e 0,22 no claro. Preto e branco puros cansam mais em blocos
   grandes. [prática]
4. **Atenuado.** Vá clareando (ou escurecendo) até passar de 4,5 no `realce`.
5. **Destaque.** Um matiz longe do neutro. Escolha `sobre_destaque` pela conta, claro ou escuro.
6. **Estados.** Matizes de costume: verde perto de 150, amarelo perto de 90, vermelho perto de 25. Se o
   destaque já é um desses, **mova o estado**, não aceite dois iguais.
7. **Meça**, com `medir`, e olhe com `previa`.

A escala de 12 passos do Radix é um bom mapa do que cada degrau faz: 1 e 2 fundos, 3 a 5 componentes
(normal, sob o mouse, selecionado), 6 a 8 bordas, 9 e 10 cor cheia, 11 e 12 texto. [produto]

## Escuro ou claro

- Com visão normal, texto escuro em fundo claro costuma render mais na leitura e na revisão, em jovens e
  idosos, e a vantagem cresce com letra pequena. [estudo: Piepenbrock et al., 2013, via NN/g]
- Quem tem catarata ou meios oculares turvos pode ler melhor no escuro. [estudo: Legge et al., 1985, via
  NN/g]
- Num estudo de 2024 com 104 pessoas, em gráficos, a média quase não mudou, as pessoas variaram muito, e
  o modo preferido muitas vezes não foi o de melhor desempenho. [estudo: arXiv 2409.10841]

**Decisão:** ofereça os dois, siga o sistema por padrão quando não houver identidade definida, e guarde a
escolha. Para app de jogo e de voz usado à noite, começar no escuro é defensável: é contexto, não ciência.

**O escuro não é o claro invertido:**

- Quanto mais à frente, mais claro. Sombra quase não aparece; o degrau de tom faz o trabalho.
- Cor muito saturada vibra. Reduza o croma e suba o L.
- Letra clara em fundo escuro parece mais grossa: evite pesos finos **e** o excesso de negrito.
- Preto puro economiza bateria em OLED, mas pode borrar na rolagem. Deixe como opção.

## Daltonismo

O vermelho-verde atinge cerca de 8% dos homens e 0,4% das mulheres de origem europeia, e de 4% a 6,5% dos
homens chineses e japoneses. [estudo: Birch, 2012]

- Verde "falando" e vermelho "erro" são o par que mais se confunde. **Diferença de claridade** resiste mais
  que diferença de matiz: verde claro com vermelho médio, por exemplo.
- Sempre some um segundo sinal: ícone cortado no mudo, palavra no erro, forma na bolinha.
- O `medir` simula os três tipos, com as matrizes de Machado et al. (2009), e avisa os pares próximos.
  O limite de 0,10 no Oklab é **nosso**, não de norma.
- Para séries de dados, a paleta de Okabe e Ito foi feita para isso:
  `#E69F00 #56B4E9 #009E73 #F0E442 #0072B2 #D55E00 #CC79A7 #000000`. [produto: Color Universal Design]

## Significado

- Os **costumes de interface** valem: vermelho destrói ou falhou, amarelo avisa, verde está ativo ou deu
  certo. Quebrar isso custa erro.
- **Psicologia das cores é frágil.** A revisão de Elliot (2015) diz que a área está no começo, com amostras
  pequenas, cor mal controlada e efeito dependente de cultura e contexto, e pede cautela com aplicação
  prática. [estudo] Não justifique uma paleta com "azul transmite confiança". Justifique com
  contraste, distinção e identidade.

## Erros comuns

- Cinza puro ao lado de uma cor viva: parece sujo. Puxe o cinza para o matiz da casa.
- Texto cinza sobre fundo colorido. Use a cor `sobre_…` daquele fundo.
- Destaque e perigo parecidos (laranja e vermelho). Aconteceu numa proposta nossa: ver [04](04-paletas.md).
- Gradiente roxo com azul, brilho em volta de tudo, texto em gradiente: a cara de tela gerada
  ([13](13-referencias-visuais.md)).
- Transparência em cascata: cada camada muda o contraste. Prefira a cor final, opaca.
