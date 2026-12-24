# 02. Percepção e cognição

O que se sabe sobre quem olha a tela, com o limite de cada ideia. Uma regra usada fora do limite atrapalha.

## O olho agrupa antes de ler (Gestalt)

| Princípio | O que acontece | Na tela |
|---|---|---|
| Proximidade | O que está perto parece junto | Espaço dentro do grupo menor que o de fora: 8 dentro, 24 fora |
| Região comum | Uma área com fundo próprio vira grupo | Mais forte que proximidade. Um painel basta; não precisa de borda **e** fundo **e** sombra |
| Semelhança | O que se parece tem o mesmo papel | Texto clicável com a cor do texto comum não parece clicável |
| Continuidade | O olho segue linhas e bordas | Alinhar à esquerda cria uma linha sem desenhá-la |
| Figura e fundo | Algo vem para a frente | Menu e diálogo se destacam por tom, borda ou sombra |
| Destino comum | O que se move junto está junto | Um painel e seu conteúdo animam como uma peça |

Base: Wertheimer (1923) e a revisão de Wagemans et al. (2012). [estudo] Quando dois princípios brigam,
região comum e ligação costumam vencer proximidade, e proximidade vence semelhança. [prática]

## O que salta aos olhos

Cor, tamanho, orientação e movimento se acham sem procurar item por item, quando **um só** item difere.
[estudo: Treisman e Gelade, 1980] Combinação de dois traços, não: achar "o vermelho e redondo" entre
vermelhos quadrados e azuis redondos exige varrer a lista.

- Reserve o sinal mais forte (cor viva, movimento) para o que pede ação agora.
- Dois itens piscando se anulam. Um selo vermelho em cada linha vira textura.
- O movimento no canto do olho puxa a atenção mesmo sem querer: não anime o que não importa.

## Fitts: o tempo de acertar um alvo

O tempo cresce com a distância e cai com o tamanho: `T = a + b · log2(D/L + 1)`. [estudo: Fitts, 1954;
forma de MacKenzie, 1992]

- Dobrar o tamanho ajuda tanto quanto reduzir a distância pela metade.
- A área clicável pode ser maior que o desenho. Linha inteira clicável, não só o texto.
- Com o mouse, a borda da tela segura o ponteiro: o canto é um alvo enorme, com a janela maximizada.
- Ação perigosa não fica colada na ação frequente. Distância também protege.
- Menu no lugar do clique encurta o caminho.

**Limite:** fala de apontar, não de achar. Um alvo grande no lugar errado continua lento.

## Hick: o tempo de escolher

O tempo de decidir cresce com o logaritmo do número de opções **igualmente prováveis**. [estudo: Hick,
1952; Hyman, 1953]

**Limite:** não quer dizer "tenha poucas opções". Numa lista ordenada e conhecida, a pessoa procura, não
decide. Esconder opções em submenus costuma ser pior que mostrar uma lista bem agrupada. Use a ideia para
dar um padrão bom e destacar a escolha provável.

## Memória

- Cabem cerca de **4** blocos na memória de trabalho. [estudo: Cowan, 2001] O "7 mais ou menos 2" de Miller
  (1956) fala de repetir listas na hora, e **não** é limite de itens de menu, porque o menu está à vista.
- Não faça a pessoa levar informação de uma tela para outra. Mostre o que ela precisa onde ela precisa.
- Reconhecer é mais fácil que lembrar: histórico, busca com sugestão, atalho escrito ao lado.
- Quebre códigos em blocos: `4821 9037`. Aceite colar com e sem espaço.

## Atenção e contexto

- **Cegueira por desatenção:** quem está concentrado numa tarefa deixa passar o que muda em outro lugar.
  [estudo: Simons e Chabris, 1999] No jogo, ninguém vê um texto que apareceu no canto. Estado crítico pede
  mais de um canal: som, cor e forma.
- **Costume com avisos:** aviso repetido deixa de ser lido. Diálogo que sempre se confirma vira clique
  automático.
- **Interrupção custa caro** para retomar. Prefira um sinal que espera a um que interrompe.

## Modelo mental

A pessoa usa o app novo com as regras dos apps que conhece. [livro: Norman] Quando a realidade difere,
ou o desenho mostra a diferença, ou ela erra.

Caso medido, em videoconferência: a maioria das pessoas entende "mudo" como "o app não acessa o meu
microfone". Dos 223 participantes, 173 marcaram só "na reunião e com o microfone aberto" como a hora em
que o app pode usá-lo, e o estudo mostrou que alguns apps liam o microfone mesmo no mudo. [estudo: Yang et
al., 2022] Se o app precisa ouvir no mudo (para avisar "você está mudo"), diga isso.

As duas lacunas de Norman, úteis para achar o defeito: a de **execução** (sei o que quero, não sei como)
e a de **avaliação** (fiz, não sei se funcionou). Rótulo e aparência de clicável fecham a primeira;
resposta imediata fecha a segunda.

## Primeira impressão e beleza

- O julgamento visual sai em 17 a 50 ms. Complexidade alta derruba a nota mesmo de telas familiares.
  [estudo: Tuch et al., 2012]
- Existe a ideia de que o bonito parece mais usável. Num teste com 80 pessoas e quatro versões de uma loja,
  a estética **não** mudou a usabilidade percebida; a usabilidade é que mudou a nota de beleza depois do
  uso. [estudo: Tuch et al., 2012] Outros estudos acharam o contrário. Beleza conta; não conserta.

## Do que vale desconfiar

| Dizem | O que se sabe |
|---|---|
| "Máximo de 7 itens no menu" | Leitura errada de Miller |
| "Tudo em até 3 cliques" | O que importa é cada clique ser óbvio e ir na direção certa [prática] |
| "Vermelho aumenta conversão", "azul transmite confiança" | Efeitos pequenos, dependentes de contexto e cultura ([03](03-cor.md)) |
| "As pessoas não rolam a página" | Rolam, se a tela mostra que há mais [prática] |
| "Proporção áurea" | Sem vantagem demonstrada em interface. Uma escala consistente basta |
