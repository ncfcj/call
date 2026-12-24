# 14. Chat, voz e vídeo

Padrões do nosso tipo de produto. Onde não há fonte, é **[prática]** ou proposta nossa: teste.

## O contexto manda

A pessoa está em outra coisa (jogo, trabalho) e olha o app por um segundo. Então:

- O estado da chamada se lê **de longe e de relance**.
- As ações da chamada funcionam sem a janela na frente (atalho global, aviso, bandeja).
- O app quieto é invisível: sem movimento, sem gasto, sem interrupção à toa.

## Os estados que não podem falhar

Em ordem de estrago quando a pessoa se engana:

| Estado | Erro que causa | Como mostrar |
|---|---|---|
| Microfone aberto | ser ouvido sem saber | ícone sempre visível, forma diferente, e retorno quando a voz sai |
| Tela ou câmera no ar | mostrar o que não queria | sinal fixo dentro e fora do app, com "Parar" à mão |
| Mudo | falar sozinho | ícone cortado; avisar quando fala no mudo |
| Sem som | achar que ninguém responde | sinal diferente do mudo |
| Reconectando | repetir frases ao vento | faixa fixa: o que parou e o que está sendo feito |
| Só o envio falhou | todos ouvem menos você | dizer exatamente isso |

Cada um precisa de **dois sinais**, no mínimo (forma e cor, ou palavra e cor), e de um som quando a pessoa pode não
estar olhando. Mudo ligado e mudo desligado **não podem** diferir só pela cor.

"Avisar que você fala no mudo" exige ouvir o microfone no mudo. A maioria das pessoas espera que isso não
aconteça ([02](02-percepcao-e-cognicao.md)). Faça só no próprio computador, sem enviar nada, e diga isso na
configuração.

## Quem está falando

- Resposta em até ~100 ms, e apaga com um pequeno atraso (200 a 400 ms), para não piscar entre sílabas.
- O contorno existe sempre e só muda de cor, para nada pular.
- Contorno mais claro **e** mais um sinal (ícone de onda, nome em peso maior), por causa do daltonismo.
- Não reordene as pessoas conforme falam. A posição fixa é o que deixa achar alguém.

## Barra da chamada

- Ordem estável: microfone, som, câmera, tela, opções. **Sair** separado, com mais espaço.
- Neutros quando está tudo normal; cor só no que foge do normal. Se tudo é colorido, o mudo não aparece.
- Alvos de 40 px ou mais. São os botões mais usados do app.
- Lugar fixo: a barra não muda de posição entre as telas.
- Mostre **onde** você está e há quanto tempo.

## Grade de pessoas e tela

- Tela compartilhada ganha a área; as pessoas vão para uma faixa.
- Tela inteira visível, com tarja se preciso. Câmera pode cortar as bordas; texto de tela nunca.
- Nome sobre o vídeo: faixa opaca ou quase, sempre no mesmo canto.
- Sem câmera: avatar no mesmo bloco, do mesmo tamanho.
- De 1 a 2 pessoas, limite o tamanho; um rosto de 1.400 px incomoda.
- Tela cheia: controles somem depois de ~3 s sem mouse, voltam ao mover. Esc sai.
- Quem transmite vê uma prévia **e** quem está assistindo.

## Escolher o que compartilhar

Miniaturas de verdade, separadas em telas e janelas, com o nome. Marque a escolha antes de começar. Qualidade em
palavras do uso ("Jogo, mais fluido" e "Texto, mais nítido"), com o número ao lado. Diga se o som vai junto.

## Chat

- Agrupe mensagens seguidas da mesma pessoa; hora no grupo, e em cada linha com o mouse em cima.
- **Não mova o que estou lendo.** Chegou mensagem e estou lá em cima? Mostre "3 novas" e deixe-me ir.
- Linha "novas" onde parei.
- Enviar é imediato: a mensagem entra atenuada, confirma sozinha, e a falha fica na própria mensagem com "Tentar
  de novo".
- Rascunho guardado por conversa.
- Ações da mensagem no mouse em cima e no botão direito.
- Imagem com espaço reservado antes de carregar, para o texto não pular.
- "Digitando" não empurra a caixa.

## Não lidos e menção

Dois níveis bastam: **há algo novo** (nome em negrito, texto cheio) e **é com você** (número no destaque). Selo
numérico em tudo faz a pessoa ignorar todos. Grupo fechado herda o sinal mais forte do que tem dentro.

## Notificações

| Merece | Som e aviso | Só marca |
|---|---|---|
| Ligação para mim | sim | |
| Mensagem privada, menção | sim, com ajuste | |
| Alguém entrou na sala em que estou | som curto | |
| Mensagem de canal | | sim |
| Novidade do app | | sim, uma vez |

- Junte várias em uma. Nunca dez sons seguidos.
- Respeite o "Não perturbe" e o "Assistente de Foco".
- O aviso leva ao lugar certo.
- Quem transmite a tela não quer a mensagem privada aparecendo: ofereça esconder o conteúdo.
- Ajuste por conversa, com um "silenciar por 1 hora" fácil.

## Aviso por cima do jogo

- Pequeno, num canto, sem roubar foco nem clique.
- Só o que muda: quem fala, estado do meu microfone, quem ligou.
- Texto com faixa por trás: o fundo é imprevisível.
- Posição escolhida pela pessoa, e fácil de desligar.
- Modo de janela, anticheat e desempenho são questões técnicas: decida antes de desenhar.

## Pessoas

Iniciais e cor estáveis quando não há foto. Nome cortado mostra o começo; o inteiro na dica. Volume por pessoa a um
clique, e o valor diferente do normal aparece marcado, para ninguém achar que o outro está com defeito.
