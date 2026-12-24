# 09. Movimento e tempo

## Tempo de resposta

| Até | Parece | O que mostrar |
|---|---|---|
| 100 ms | imediato, causado por mim | só o resultado |
| 1 s | atraso notado, raciocínio inteiro | mude o estado do controle |
| 10 s | atenção no limite | indicador; acima de ~2 s, texto do que está fazendo |
| mais que 10 s | a pessoa sai para outra coisa | progresso real, cancelar, avisar no fim |

[livro: Miller, 1968; Nielsen, 1993] São ordens de grandeza, não limites exatos.

- **Responda em 100 ms sempre**, mesmo que o trabalho demore: o botão afunda, a mensagem entra na lista como
  "enviando".
- **Interface otimista:** mostre o resultado já e corrija se falhar. Boa para enviar, reagir, silenciar. Ruim
  para o que não pode parecer feito sem estar (apagar conta, "você está sendo ouvido").
- **Segure o indicador por ~300 ms.** Se a resposta chegar antes, ele nem pisca.
- Barra de progresso que anda para trás ou para em 99% é pior que um indicador honesto. O desenho da barra muda
  a duração percebida. [estudo: Harrison et al., 2010] Use para acalmar, não para mentir.
- Contagem regressiva de reconexão dá controle: some um "Tentar já".

## Para que serve o movimento

1. **Continuidade:** de onde veio e para onde foi.
2. **Resposta:** o toque pegou.
3. **Atenção:** só o que pede ação.
4. **Estado que dura:** está carregando, está falando.

Se não é um desses, corte. Animação de uso diário cansa rápido.

## Quanto e como

| Movimento | Duração | Curva |
|---|---|---|
| Mouse em cima, pressionar | 0 a 100 ms | qualquer |
| Menu, dica, aviso | 100 a 200 ms | desacelera na entrada |
| Gaveta, diálogo | 200 a 300 ms | desacelera; na saída, mais curta |
| Troca de página | 250 a 350 ms no toque; no desktop, nada ou quase | |

[prática] Os tokens do Material 3 vão de 50 a 200 (curtos), 250 a 400 (médios) e 450 a 600 ms (longos).
[código: `MotionTokens.kt`, dez/2026]

- **Entrada desacelera, saída acelera**, e a saída é mais rápida.
- Anime posição, escala e transparência. Mudar largura e altura refaz o layout a cada quadro.
- O foco do teclado aparece **na hora**.
- Tudo pode ser interrompido. O clique seguinte não espera a animação.
- Mola com balanço em botão de trabalho cansa; guarde para um momento especial, se houver.

## Material 3 Expressive, sem exagero

O Google relata 46 estudos com mais de 18 mil pessoas, e que elementos-chave foram achados até 4 vezes mais
rápido em telas expressivas. O mesmo texto conta onde piorou: trocar uma lista por capas espalhadas e tirar
rótulos das ações de e-mail. [produto] A lição que vale para todos: **tamanho, cor e agrupamento na ação
principal ajudam; trocar padrão conhecido por enfeite atrapalha.** É pesquisa do próprio fabricante.

## Respeitar quem não quer movimento

- Movimento amplo causa enjoo em parte das pessoas. Leia a preferência do sistema (Windows: "Efeitos de
  animação"; Android: "Remover animações") e troque deslocamento por aparecer simples.
- Nada pisca mais de 3 vezes por segundo. [norma: 2.3.1] É risco de convulsão, não de gosto.
- O que se move sozinho por mais de 5 s ao lado de outro conteúdo precisa de pausa. [norma: 2.2.2]
- GIF e figurinha animada: pare quando a janela perde o foco, e ofereça não tocar sozinho.

## Custo

Num app que fica aberto o dia todo, animação que nunca para impede a tela de descansar: gasta processador,
placa e bateria, e disputa com o jogo. Regra do Call: **nada anima com o app parado**. Anime só enquanto há
mudança e pare de pedir quadros no fim ([11](11-iced.md)).
