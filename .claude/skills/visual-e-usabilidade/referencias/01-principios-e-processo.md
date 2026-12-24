# 01. Princípios e processo

## Usabilidade é medida contra uma tarefa

A ISO 9241-11 define usabilidade como o quanto **pessoas específicas** alcançam **objetivos específicos**
com eficácia, eficiência e satisfação, num **contexto de uso**. [norma] Consequência prática: "esta tela é
boa?" não tem resposta. "Quem está jogando consegue se silenciar em menos de 2 segundos, sem errar?" tem.

O ciclo da ISO 9241-210, em quatro atividades que se repetem: entender o contexto de uso, definir o que as
pessoas precisam, produzir soluções, avaliar com elas. [norma] Parar na terceira é o erro comum.

## As sete da ISO e as dez de Nielsen

Use como lista de perguntas, não como regra a citar.

| ISO 9241-110:2020 [norma] | Pergunta para a tela |
|---|---|
| Adequação à tarefa | Tem algo aqui que não ajuda a tarefa? Falta algo que ela pede? |
| Autodescrição | Dá para saber onde estou, o que aconteceu e o que posso fazer, sem manual? |
| Conformidade com a expectativa | Funciona como o resto do app e como o sistema onde ele roda? |
| Facilidade de aprender | Dá para descobrir explorando, sem medo de estragar? |
| Controle | A pessoa pode parar, voltar, mudar a ordem e adaptar? |
| Robustez a erros | O erro é evitado? Se acontece, é barato consertar? |
| Engajamento | Convida e respeita, sem truque para prender? |

| Heurística de Nielsen [produto: NN/g, revisão de 2024] | No Call, por exemplo |
|---|---|
| 1. Visibilidade do estado do sistema | "Voz reconectando", o microfone mudo |
| 2. Linguagem do mundo real | "Sair da chamada", não "desconectar do transporte" |
| 3. Controle e liberdade | Esc fecha o diálogo; dá para cancelar o envio |
| 4. Consistência e padrões | O mesmo ícone de mudo em toda tela |
| 5. Prevenção de erros | Desligar fica separado de silenciar |
| 6. Reconhecer em vez de lembrar | O atalho aparece na dica do botão |
| 7. Flexibilidade e eficiência | Atalhos e botão direito para quem já conhece |
| 8. Estética e minimalismo | Cada item extra tira atenção dos outros |
| 9. Ajudar a sair do erro | Diz o que houve e o que fazer |
| 10. Ajuda e documentação | Perto da dúvida, curta |

## O processo, no tamanho do trabalho

| Mudança | Antes de codar | Depois |
|---|---|---|
| Ajuste (texto, cor, espaço) | token certo e contraste | captura antes e depois |
| Componente novo ou estado novo | olhar os existentes, listar os estados | captura de cada estado, teclado |
| Tela nova | frase da tarefa, dois ou três rascunhos diferentes, escolher | lista de entrega e uma pessoa tentando |
| Reorganizar o app ou trocar a identidade | decisão do dono, com opções | teste com 3 a 5 pessoas, dá para voltar atrás |

**Rascunhos diferentes de verdade.** Três versões da mesma ideia não são três opções. Mude a estrutura:
lista ou mapa, tudo à vista ou por etapas, painel ou janela.

**Comece sem cor.** Em tons de cinza, só tamanho, peso, posição e espaço carregam a hierarquia. Se não
funciona assim, a cor vai esconder o problema. [prática]

**Teste do olho apertado.** Desfoque a captura ou afaste-se: o que ainda aparece é o que a tela diz que é
importante. Compare com a tarefa.

## Como decidir entre duas opções

Na ordem. O primeiro critério que separa as duas decide:

1. **Alguém fica de fora?** Contraste, teclado, daltonismo, letra grande. Eliminatório.
2. **Qual evita o erro mais caro?** Por exemplo, falar com o microfone aberto sem saber.
3. **Qual é mais rápida na tarefa mais frequente?** Não na tarefa rara.
4. **Qual segue o que a pessoa já conhece** do sistema e do próprio app?
5. **Qual é mais simples de construir e manter**, e pesa menos parada?
6. **Qual combina com a identidade?**
7. Empatou: escolha a mais fácil de desfazer e observe.

## Força da evidência

Muito do que circula como "lei de UX" é regra de bolso. Do mais forte para o mais fraco:

1. Norma com critério testável (WCAG).
2. Efeito repetido em muitos estudos (Fitts, daltonismo, limite de memória).
3. Um estudo com medição, num contexto parecido.
4. Relato de um produto grande: mostra o que funcionou **para eles**.
5. Costume e opinião.

Desconfie de porcentagem sem método, de "o cérebro prefere" e de tabela de psicologia das cores
([03](03-cor.md)).

## Conflito comum: novo ou familiar

As pessoas avaliam uma tela em 17 a 50 ms, e gostam mais das que são simples **e** parecem com o que
esperam daquela categoria. [estudo: Tuch et al., Google, 2012, sobre sites] Isso puxa contra a vontade de
ser diferente. A saída: **ser familiar no comportamento e próprio na aparência**. Onde fica o campo de
mensagem, como se responde, o que o Esc faz: siga o costume. Cor, fonte, forma, ritmo e tom: faça seus.
