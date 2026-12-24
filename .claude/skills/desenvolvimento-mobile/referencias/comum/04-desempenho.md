# Desempenho: os números e o método

Como medir e otimizar em geral: `fundamentos-de-computacao` e `rust-performatico`. Ferramentas de cada sistema: [android/06-desempenho.md](../android/06-desempenho.md)
e [ios/06-desempenho.md](../ios/06-desempenho.md).

## Prazos

| O quê | Alvo | Origem |
|---|---|---|
| Resposta a um toque | abaixo de 100 ms parece imediato | [doc: I18] |
| Trabalho por quadro | 16,7 ms a 60 Hz; 8,3 ms a 120 Hz, **somando tudo** | [conta] |
| Travada que a Apple começa a apontar | thread principal ocupada por mais de 250 ms | [doc: I18] |
| Quadro congelado no Android | acima de 700 ms | [doc: A29] |
| App "não está respondendo" (ANR) | 5 s sem tratar um toque | [doc: A30] |
| Primeira tela útil a frio | até 1 s num aparelho intermediário | [prática] |
| Rolagem no iOS | até 10 ms de atraso por segundo é bom; acima de 50 é grave | [doc: I19] |
| Quedas no Android, pela Play | mau acima de 1,09% das pessoas por dia; ANR acima de 0,47% | [doc: A28] |

Movimento irregular incomoda mais que atraso constante: 50 ms sempre iguais passam despercebidos; 8 ms que às vezes viram 16 aparecem como tranco. [doc: I17]

## O método

1. **Reproduza no aparelho certo**: um intermediário de 3 ou 4 anos, build de release, bateria sem cabo. Simulador e build de depuração mentem: o Compose em depuração
   pode ser várias vezes mais lento, e o simulador do iPhone usa a CPU do Mac.
2. **Escolha uma medida e um alvo** antes de mexer.
3. **Grave o rastro** (Perfetto, Instruments) e ache *quem ocupa a thread principal* ou *quem acorda o aparelho*.
4. Mude **uma** coisa. Meça de novo, várias vezes: use mediana e p90, não a melhor rodada.
5. Ponha um teste ou alerta para não voltar.

## Onde quase sempre está o problema

| Sintoma | Suspeitos, em ordem |
|---|---|
| Abre devagar | trabalho na inicialização (bibliotecas, banco, rede); primeira tela pesada; esperar a rede para desenhar |
| Rolagem com trancos | item refeito sem precisar; imagem decodificada no tamanho original; lista sem chave estável; conta dentro da função de tela |
| Congela ao tocar | disco, rede, JSON ou criptografia na thread principal; trava disputada com outra thread |
| Memória sobe sem parar | ouvinte que não sai; imagem grande; cache sem teto; tela presa por referência |
| Esquenta | vídeo por software; 60 fps onde 30 bastam; animação invisível; laço que acorda sem trabalho |
| Bateria some com o app fechado | batimento, temporizador, localização ou trava de CPU esquecida |
| App fechado "do nada" no fundo | memória alta no fundo; gastou o tempo permitido; economia do fabricante |

## Abrir rápido

1. Desenhe com o que está no disco; atualize depois.
2. Nada de rede antes da primeira tela.
3. Inicialize cada biblioteca **no primeiro uso**. Meça quanto cada uma custa.
4. A primeira tela é simples: sem mapa, vídeo ou lista de mil itens.
5. Meça a primeira imagem **e** o primeiro momento em que dá para usar. O segundo é o que a pessoa sente.

## Listas

São a tela mais comum e a que mais trava. O necessário: criar só o visível, **chave estável** por item (nunca a posição), item que não muda não se refaz, imagem no
tamanho exibido, altura previsível, e página do banco em vez de tudo na memória. Em conversa, ancore no fim: mensagem nova não pode empurrar quem está lendo o histórico.

## Tamanho do app

App menor é mais baixado, atualiza em rede ruim e carrega mais rápido. Em ordem de ganho: tirar arquitetura de CPU que não se usa, remover código morto (R8 no Android),
símbolos do nativo fora do pacote, imagem em formato moderno ou vetor, e pensar antes de cada biblioteca.

## Mídia ao vivo

Áudio, vídeo e tela têm regra própria: a skill `transmissao-multimidia`. No celular, some três cuidados:

- **O callback de áudio é tempo real**: não aloca, não trava, não faz disco, rede nem log. Converse com o resto por fila sem trava. [doc: A16]
- **Decodifique e desenhe direto na superfície**, sem passar pela memória do app.
- **Escolha a qualidade pelo que se sustenta por 30 minutos**, não pelo que o aparelho consegue por 1.
