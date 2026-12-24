# 05. Tipografia

Num app, quase tudo é texto. A fonte e a escala mudam mais a cara e o conforto que qualquer enfeite.

## Escala

Poucos tamanhos, cada um com um papel. Escala de interface cresce pouco, em razão de 1,125 a 1,2; escala de
página de divulgação cresce muito.

| Papel | Windows [produto] | Material 3 [produto] | Call hoje [nosso] |
|---|---|---|---|
| Apoio, hora, selo | 12 / 16 | 11 a 12 / 16 | 11 e 12 |
| Texto | 14 / 20 | 14 / 20 e 16 / 24 | 13 e 14 |
| Subtítulo | 20 / 28 | 16 / 24 | 16 e 18 |
| Título | 28 / 36 | 22 / 28 | 20 |

Leia "tamanho / altura da linha", em px efetivos no Windows e em sp no Android.

- **Menor tamanho:** 12 em peso regular no Windows, onde a recomendação é usar 14 quando for semibold.
  [produto: Microsoft] 11 só em selo de uma palavra.
- **Entrelinha:** perto de 1,4 a 1,5 no texto corrido; 1,2 a 1,3 em títulos. Linha mais longa pede mais.
- **Peso:** dois bastam. Regular e semibold (600). Negrito em tudo é negrito em nada.
- **Hierarquia:** mude **um** ou dois atributos entre níveis (peso e cor, por exemplo), não quatro.

## Comprimento da linha

Uma revisão da literatura sugere não passar de cerca de 70 caracteres. [estudo: Nanavati e Bias, 2005] Os
estudos de leitura em tela variam bastante com o tamanho e a tarefa. Texto corrido: mire 45 a 75.

**Chat é diferente:** mensagens são curtas, e a largura toda ajuda a caber mais. O Call decidiu manter a
largura toda ([16](16-no-call.md)). Se um dia houver mensagem longa com formatação, limite o bloco, não a
lista.

## Regras de escrita na tela

- Só a primeira letra maiúscula, também em títulos e botões. [produto: Microsoft] Caixa alta é mais lenta de
  ler em frases e virou marca de tela genérica.
- Alinhe à esquerda. Centralize só o que é curto e isolado, como uma tela vazia.
- Reticências com o caractere `…`. Corte nomes compridos com `…` e mostre o nome inteiro na dica.
- Números que mudam ou se comparam (relógio, contagem, tabela): **algarismos de largura igual** (tabular), para
  não dançar. Se a fonte não tem, use a mono só nos números.
- Datas e números no formato brasileiro: `21:14`, `24/12/2026`, `1.234,5`.
- Tom, aspas e acentos: teste a fonte com `ã õ ç É À ü`, `“ ”`, `Il1 O0`.

## Escolher a fonte

1. **Licença** que permite embutir. A OFL permite, com o arquivo de licença junto. Uma fonte com "Reserved
   Font Name" (IBM Plex, Source) **não pode manter o nome** se você mudar o arquivo, e fazer subconjunto
   normalmente conta como mudança: distribua o arquivo original, troque o nome ou escolha outra. [norma: OFL 1.1 e
   a página dela sobre nomes reservados]
2. **Texto primeiro:** letras abertas, altura de x grande, `I`, `l` e `1` diferentes, bom em 13 e 14.
3. **Pesos** de que você precisa: regular e semibold no mínimo.
4. **Alfabetos:** latino com acentos. O resto cai na fonte do sistema.
5. **Personalidade** fica no título, onde aparece pouco e grande.

## Pares livres para estudar

Todas têm a licença OFL no repositório do Google Fonts (conferido em 24/12/2026).

| Título | Texto | Números e código | Caráter |
|---|---|---|---|
| Bricolage Grotesque | Atkinson Hyperlegible Next | Atkinson Hyperlegible Mono | Voz própria no título, muito legível no texto. A recomendada na spec do Call |
| Space Grotesk | IBM Plex Sans | IBM Plex Mono | Técnico |
| Fraunces | Source Sans 3 | Source Code Pro | Editorial. Serifa em título de app é arriscada |
| Familjen Grotesk | Instrument Sans | JetBrains Mono | Limpo, com detalhes |
| Schibsted Grotesk | a mesma | JetBrains Mono | Notícia, sóbrio, uma família só |
| Red Hat Display | Figtree | a mesma, tabular se houver | Amigável |

Uma família só, com dois pesos, é uma escolha boa para app. Mais de três famílias, nunca.

A Atkinson Hyperlegible foi feita pelo Braille Institute para baixa visão, separando letras parecidas.
[produto] Não achei medição independente de que ela acelera a leitura de quem enxerga bem: escolha pelo
desenho, não por uma promessa.

**Usadas demais:** Inter, Roboto, Poppins, Montserrat e a fonte do sistema no título. Não são ruins. Só não
distinguem ninguém. No texto pequeno, a do sistema continua excelente e não pesa no instalador.

## Embutir

- Arquivos **estáticos**, só os pesos usados. Fontes variáveis pedem teste ([11](11-iced.md)).
- Meça o instalador ou APK antes e depois.
- Guarde a licença ao lado do arquivo, como o `digits-OFL.txt` do Call.
- Confira num monitor comum a 100%, onde o texto pequeno sofre mais, e não só numa tela de alta densidade.
- Trocar de fonte muda a largura de tudo. Refaça as capturas das telas apertadas.
