# 15. Avaliar e medir

## Qual método

| Pergunta | Método | Custo |
|---|---|---|
| Tem defeito óbvio? | revisão heurística | 1 a 2 h |
| Dá para usar? Onde trava? | teste de tarefa com 3 a 5 pessoas | meio dia |
| A é melhor que B? | teste com medida e gente suficiente | alto; com poucos usuários, raramente dá |
| As pessoas acham? | teste de "onde você clicaria" | baixo |
| Estão satisfeitas? | questionário (SUS), conversa | baixo |
| O que fazem de verdade? | medida de uso, com aviso | contínuo; pese a privacidade |

## Revisão heurística

1. Escolha a tarefa. Faça com o app de verdade, duas vezes: uma livre, outra anotando.
2. Passe pelas dez heurísticas do [01](01-principios-e-processo.md), pelas regras adaptadas do
   [13](13-referencias-visuais.md) e pelo roteiro do [10](10-acessibilidade.md).
3. Cada achado: **o que** acontece, **onde**, **quem** sofre, **gravidade**, **correção**.
4. Ordene por gravidade. Diga também o que está bom, para ninguém "consertar".

| Gravidade | Quer dizer |
|---|---|
| 4 | impede a tarefa ou exclui alguém |
| 3 | atrapalha muitos, ou causa erro caro |
| 2 | incomoda, há contorno |
| 1 | acabamento |

É opinião treinada: acha muitos problemas, inventa alguns e perde outros. Não substitui ver alguém usando.

## Teste com pessoas

**Preparo.** Três a cinco tarefas escritas como situação, sem usar as palavras da tela: "O barulho do Bruno está
alto demais. Resolva só para você." Nunca "Clique com o botão direito em Bruno".

**Durante.** Peça para pensar em voz alta. Fique calado. Travou? Conte até dez antes de falar. Perguntou "é aqui?",
devolva: "o que você esperava?".

**Anote.** Conseguiu, conseguiu com ajuda, não conseguiu; tempo; erros; a frase exata.

**Depois.** O que acontece com duas ou mais pessoas vem primeiro. Corrija e teste de novo.

**Quantas pessoas?** Cinco acham boa parte dos problemas comuns e são um bom começo. Mas varia: ao sortear grupos de
cinco entre 60 pessoas, alguns acharam 99% dos problemas e outros só 55%; com dez pessoas, o pior caso subiu para
80%. [estudo: Faulkner, 2003] Vale mais testar três vezes com quatro pessoas, corrigindo no meio, que uma
vez com doze.

Teste com quem **não** ajudou a fazer. Amigos que já usam mostram o hábito; alguém novo mostra o app.

## Números

- **Sucesso, tempo e erro** na tarefa principal. São os que decidem.
- **SUS:** dez frases, nota de 0 a 100. A média conhecida é **68**, no meio da tabela; 75 fica perto do percentil 73.
  [produto: MeasuringU] Não é porcentagem. Com menos de uma dúzia de respostas, é só um sinal.
- **Uma pergunta por tarefa:** "Foi fácil ou difícil?", de 1 a 7.
- Teste A/B pede muita gente. Com dezenas de usuários, o resultado é ruído: observe em vez de contar.
- Compare com antes. Um número sozinho não diz nada.

## Captura de tela

- Sempre antes e depois, mesma janela, mesmos dados, mesma escala.
- Tamanhos: o mínimo (960 × 600), um comum (1280 × 720) e um grande (1920 × 1080).
- Conteúdos: vazio, normal, cheio, nome comprido, erro.
- Olhe em tons de cinza e desfocada.
- Amplie as junções: alinhamento de ícone, texto cortado, borda dobrada.

## Lista de entrega

Responda cada linha com sim, não ou não se aplica. Um "não" precisa de motivo escrito.

**Tarefa**
- [ ] A tarefa principal ficou clara e com menos passos, ou igual
- [ ] Há uma ação principal, e só uma
- [ ] Nada que já funcionava mudou de lugar sem necessidade

**Estados**
- [ ] Vazio, carregando, erro, sem conexão, cheio e nome comprido foram vistos na tela
- [ ] Todo botão tem normal, mouse em cima, pressionado, foco (se a plataforma dá) e desabilitado
- [ ] Nada pula quando o estado muda

**Visual**
- [ ] Só tokens: nenhuma cor, espaço, raio ou tamanho solto
- [ ] Cor nova medida no pior fundo; destaque longe do perigo
- [ ] Nenhuma informação só por cor
- [ ] Alinhado, conferido na captura ampliada

**Texto**
- [ ] As mesmas palavras do resto do app, frase com inicial maiúscula, plural certo
- [ ] Erro diz o que houve e o que fazer
- [ ] O que não tem volta diz a consequência

**Alcance**
- [ ] Dá para fazer pelo teclado, ou a limitação está registrada
- [ ] Ícone que age tem nome; dica no desktop
- [ ] Android: 48 dp, letra a 200%, TalkBack
- [ ] Sem movimento que não para

**Prova**
- [ ] Capturas de antes e depois, no tamanho mínimo e num grande
- [ ] CPU com o app parado não subiu
- [ ] Alguém tentou a tarefa, ou está dito que falta testar
