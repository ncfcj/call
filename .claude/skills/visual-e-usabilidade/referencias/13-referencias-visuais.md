# 13. Referências visuais e identidade

## Como usar referência sem copiar

1. Escolha referências por **problema**, não por beleza: "como mostram quem está falando com 8 pessoas?".
2. Pegue três, de tipos diferentes, e uma de fora de software.
3. Para cada uma, escreva: o que faz, **por que** funciona ali, o que não serve para nós.
4. Leve o princípio, não o pixel. Nome, logotipo, ícones, ilustrações e fonte proprietária dos outros nunca entram.
5. Uma captura mostra um estado bonito. Use o produto, ou procure o fluxo inteiro.

## Produtos para estudar

Observações nossas e relatos dos fabricantes. Os produtos mudam: abra e confira.

| Produto | Estude | Não leve |
|---|---|---|
| **Linear** | hierarquia calma, navegação apagada, teclado, tema gerado de 3 variáveis | a cara em si, já copiada em toda parte |
| **Slack** | seções recolhíveis, não lidos, o redesenho com 100 clientes testando | a quantidade de botões que levou ao redesenho |
| **Telegram** (desktop) | rapidez, densidade, resposta imediata ao enviar | menus fundos |
| **Signal** | poucas opções, confiança dita em palavras simples | |
| **Mumble** e **TeamSpeak** | a árvore de salas com gente dentro, que cabe numa janela pequena; aviso por cima do jogo | aparência datada, configuração técnica na frente |
| **Discord** | entrar na sala com um clique, volume por pessoa, aviso no jogo | **a aparência**: é de quem o Call quer se afastar |
| **Google Meet**, **Zoom** | barra da chamada, aviso de que você fala no mudo | grade cheia de sobreposições |
| **Steam** (sobreposição) | falar com o jogo aberto | |
| **Raycast**, **Zed** | busca de comandos, resposta em um quadro | |
| **Things**, **Bear** | tipografia e espaço carregando tudo | |
| Console de som, rádio, painel de carro | estado visível de longe, botão que se acha sem olhar | imitar material |

## Se afastar do Discord

O que forma a imagem dele, e o que muda mais por menos esforço:

| Marca do Discord | Troca com mais efeito |
|---|---|
| Azul-arroxeado `#5865f2` e cinzas frios | matiz de fundo e destaque próprios ([04](04-paletas.md)) |
| Trilho de ícones de servidor à esquerda | árvore única ou abas |
| Quatro colunas | três, com gaveta na direita |
| Painel da pessoa com microfone no pé da coluna | chamada numa barra própria |
| Gente em círculo, servidor em quadrado arredondado | uma regra de forma sua |
| Nomes "servidor", "canal de voz" | vocabulário próprio |

**A ordem pesa mais que a cor.** Trocar só a paleta dá "Discord laranja". E preste atenção a dois fatos novos:
hoje ele tem os temas Light, Ash, Dark e Onyx (preto), e seus servidores **já são quadrados arredondados**.
[produto] Quadrado arredondado, sozinho, não afasta mais.

Mantenha o que é costume da categoria, e não da marca: Enter envia, não lidos em negrito, quem fala ganha
destaque, botão direito numa pessoa abre volume.

## Identidade em cinco decisões

Uma identidade de app cabe em poucas escolhas, repetidas sem exceção:

1. **Uma cor** de destaque e a temperatura dos neutros.
2. **Uma fonte** com voz, no título.
3. **Uma regra de forma** (raio, avatar).
4. **Um tom de texto.**
5. **Uma assinatura:** um gesto reconhecível e útil. Exemplo: o jeito de mostrar quem está falando.

Teste: tape o logotipo na captura. Dá para saber que app é?

## Cara de tela genérica

Sinais de interface montada no automático, por gente ou por IA:

- gradiente roxo com azul, brilho colorido, vidro borrado;
- cartão dentro de cartão; ícone em quadradinho colorido em cada item;
- rótulo minúsculo em CAIXA ALTA espaçada acima de cada título;
- tudo centralizado, tudo com o mesmo raio grande e a mesma sombra;
- itens unidos por ponto no meio (`A · B · C`), setas coladas no texto, bolinha de enfeite;
- emoji no lugar de ícone;
- creme, serifa e terracota: o "bom gosto" padrão do momento;
- texto que não diz nada ("Conecte-se de forma simples e poderosa").

Nenhum é proibido por lei. Cada um precisa de um motivo desta tela.

## Hallmark: as regras públicas que o Call adota nas revisões

[Hallmark](https://github.com/nutlope/hallmark) (MIT, versão 2.0.0, lida em 24/12/2026) é uma skill para páginas
web. As regras dele que são de site (primeira dobra, seções, rodapé) **não valem** para app; ele próprio separa as
telas de trabalho. Adaptação para as nossas telas:

**Piso, não se negocia**

| Regra | No app |
|---|---|
| 40 | contraste medido, no fundo real |
| 48 | nenhuma cor ou fonte solta fora dos tokens |
| 26a e 15 | foco visível, sem animação (onde o iced deixa: [11](11-iced.md)) |
| 27 | alternativa sem movimento |
| 4 | nada de cartão dentro de cartão |
| 24a | espaço sempre da escala |
| 30a | emoji não é ícone |
| 67 e 54 | sem rótulo em caixa alta espaçada, sem frase de enfeite antes do título |
| 63 | sem `·`, setas e bolinhas de enfeite |
| 17 | dica: espera com o mouse, na hora com o foco |
| 41 | cor própria para o texto sobre o destaque |
| 70 | não dizer "enviado" sem ter enviado |

**Reflexo, com motivo escrito para manter**

| Regra | No app |
|---|---|
| 74 | não usar a paleta de framework ou de outra marca |
| 23 | destaque em até ~5% da área |
| 11 | um sinal só para o mouse em cima |
| 16 | sem aviso para o que já se vê |
| 25 | texto corrido de 45 a 75 caracteres. **Exceção mantida:** mensagens do chat |
| 37 e 30b | até três famílias; um conjunto de ícones |
| 65 | creme, serifa e terracota juntos |

**O que ele pede para telas de trabalho:** a familiaridade vem primeiro; cor contida; controles de 32 a 40 px;
tabela antes de cartões; toda área com carregando, vazio, erro e cheio; movimento só para estado; e uma
**assinatura** da ferramenta.

Como revisar: liste cada achado com regra, lugar no código e correção de uma linha, separando piso, reflexo e
acabamento. O molde é a `.scratch/visual-dos-canais/spec.md`.

## Onde procurar

| Lugar | Para |
|---|---|
| [Mobbin](https://mobbin.com), [Refero](https://refero.design), [Page Flows](https://pageflows.com) | telas e fluxos de produtos reais; parte paga |
| [Material 3](https://m3.material.io) | comportamento no Android |
| [Fluent 2](https://fluent2.microsoft.design) e [Windows](https://learn.microsoft.com/windows/apps/design/) | medidas e costumes do Windows |
| [Human Interface Guidelines](https://developer.apple.com/design/human-interface-guidelines) | clareza dos princípios, e o iOS |
| [GOV.UK Design System](https://design-system.service.gov.uk) | formulário e texto, com a pesquisa por trás |
| [Padrão Digital de Governo](https://www.gov.br/ds) | componentes em português |
| [Radix Colors](https://www.radix-ui.com/colors), [oklch.com](https://oklch.com) | cor |
| [Google Fonts](https://fonts.google.com), [Fonts In Use](https://fontsinuse.com) | fontes livres; fontes em uso real |
| [Laws of UX](https://lawsofux.com) | cartões para lembrar. Leia o limite de cada uma no [02](02-percepcao-e-cognicao.md) |

Dribbble e Behance servem para clima e cor. Muitas telas de lá nunca precisaram funcionar.
