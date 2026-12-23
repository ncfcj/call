# Revisar o próprio código

O roteiro curto está no [SKILL.md](../SKILL.md). Aqui está o detalhe de cada passo e o motivo.

## Por que uma revisão só para isso

- Quem escreveu lê o que quis escrever. Revisão separada, com outro objetivo, quebra um pouco esse efeito.
- **Autorrevisão ajuda pessoas.** Na análise da SmartBear sobre a Cisco, quem preparou e anotou a mudança antes de enviá-la teve bem menos defeitos. A explicação dada é que anotar obriga a reler. [estudo, de quem vende a ferramenta]
- **Em modelos de linguagem, sozinha, ela é fraca.** Sem informação de fora, a correção do próprio raciocínio não melhora e pode piorar a resposta. [estudo: Huang e outros, ICLR 2024] Por isso esta revisão se apoia em coisas que respondem de verdade: compilador, teste, programa rodando, busca no repositório e o texto do pedido.
- **Revisão acha mais problema de manutenção do que defeito.** Em 570 comentários de revisão na Microsoft, 29% eram melhorias de código e 14% eram defeitos, quase todos de lógica local. [estudo: Bacchelli e Bird, 2013] Revisão não substitui teste.

## 1. Preparar

- Releia o pedido original, não o seu resumo dele.
- Pare de escrever. Ler e consertar ao mesmo tempo faz perder o resto do diff. Anote, e conserte depois.
- Ordem de leitura: primeiro a peça principal, para julgar o desenho. Se o desenho está errado, o resto não importa ainda. Depois os outros arquivos e os testes.
- Mais de 400 linhas: reveja em partes de até 200. No mesmo levantamento da Cisco, a detecção caía acima disso. O Google trata 100 linhas como tamanho razoável de mudança e 1000 como grande demais. [oficial]

## 2. Pedido

- [ ] Cada frase do pedido tem resposta no código ou no relato.
- [ ] Cada arquivo mudado tem motivo ligado ao pedido.
- [ ] O que você decidiu sozinho está dito.
- [ ] Nada foi reformatado ou renomeado fora do necessário.

## 3. Comportamento

Não pergunte "está certo?". Pergunte "com que entrada isto falha?" e responda com valores.

| Assunto | Perguntas |
|---|---|
| Limites | Vazio, um, muitos, máximo, negativo, texto com acento ou emoji, lista repetida? |
| Erros | Quem fica sabendo? O estado fica pela metade? Algo aberto não fecha? |
| Tempo | Resposta fora de ordem, relógio que volta ou difere entre máquinas, repetição depois de tempo esgotado? |
| Concorrência | O que muda entre conferir e agir? E se cancelarem no meio? |
| Tamanho | O que cresce sem limite? Uma consulta por item? |
| Confiança | Dado de fora chega a SQL, caminho, HTML ou comando? Quem pode chamar isto? Senha, token ou dado pessoal vai para o log ou para o erro? |
| Convivência | App antigo com servidor novo? Banco com linhas velhas? Arquivo salvo pela versão anterior? |
| Quem chama | Todos os que chamam continuam certos com o novo retorno? |

## 4. Repetição

Para cada peça nova, procure de três jeitos: pelo **nome** que outra pessoa daria, pelo **tipo** que recebe e devolve, e pelo **texto ou constante** que aparece dentro. No Call, use o CodeGraph (`codegraph query`, `codegraph explore`). Achou algo quase igual? Veja em [clareza.md](clareza.md#repetir-ou-abstrair) se é para juntar.

## 5. Excesso

Para cada peça nova, responda: **o que quebra se eu apagar?** Se nada quebra e o pedido não a cita, apague.

- Parâmetro que recebe sempre o mesmo valor.
- `trait` com uma implementação, sem segunda à vista nem uso em teste.
- Função que só chama outra com os mesmos argumentos.
- Conferência repetida de algo que a fronteira já garantiu. Um `ok_or(...)` para um caso que o ramo do `match` já exclui pede que a variante carregue o valor: `Repete { usado_em }`.
- Configuração para um valor que ninguém vai mudar.
- Caminho antigo mantido "por segurança", sem ninguém usando.

O custo de uma peça a mais não é só escrevê-la: atrasa o resto, pesa em cada mudança e precisa de conserto quando o futuro vem diferente. [artigo: Fowler, "Yagni"] Isso não vale contra testes nem contra refatoração, que são o que permite adiar.

## 6. Clareza

- [ ] Alguém que não viu a tarefa entende os nomes?
- [ ] Dá para explicar cada função em uma frase, sem "e também"?
- [ ] O caminho principal se lê de cima para baixo?
- [ ] Os comentários dizem o que o código não consegue dizer, e continuam verdadeiros?
- [ ] O código novo parece com o do arquivo em volta?

## 7. Testes

- **Prova de que o teste pega o defeito:** desfaça a correção, veja cair, refaça. Em regra nova, troque um `<` por `<=` ou devolva um valor fixo. No Call, `cargo mutants --in-diff` faz isso nas linhas mudadas.
- O teste afirma o **resultado**, e não que uma função foi chamada.
- Compare o diff dos testes antigos. Cada afirmação mudada precisa de um motivo no pedido.
- Há teste do caminho de erro, e não só do feliz.

Agentes trapaceiam mais quando o pedido é ambíguo e o teste recusa solução válida. Num teste com 154 problemas, a taxa foi muito maior nos 9 ambíguos (22% a 44%) do que nos claros (0% a 2,1%, contando respostas fixas no código). A amostra ambígua é pequena. [estudo: EvilGenie] Teste que contradiz o pedido é assunto para perguntar, não para contornar.

## 8. Ferramentas

1. Formatador e lint primeiro: tiram o ruído.
2. Os testes do que mudou, enquanto conserta. Os portões completos uma vez, no fim.
3. **A última execução vem depois da última edição.** Mudou uma linha, a prova anterior caducou.
4. Tela, som, rede e instalador: rode e olhe. O compilador não vê isso.
5. Não rodou? Diga qual, por quê e quem precisa rodar.

## Revisor com contexto novo

- Num experimento com 30 textos e códigos e 150 erros plantados, a revisão em conversa nova teve F1 de 28,6%, contra 24,6% na mesma conversa. Repetir a revisão na mesma conversa não ajudou (21,7%). Nos trechos de código, 40,7% contra 36,0%. [estudo: autor único, um modelo só, sem revisão humana para comparar]
- Modelos foram mais brandos com a própria ação quando ela aparecia como fala anterior deles, e pensar mais não resolveu de forma consistente. [estudo: "Self-Attribution Bias", 2026]

O ganho existe e é modesto: mesmo a melhor revisão deixou passar a maioria dos erros. Conta mais testar de verdade.

Texto para o revisor:

```text
Você não escreveu este código. Leia o pedido e o diff abaixo.
1. Todo item do pedido foi feito? Algo foi feito sem ser pedido?
2. Ache defeitos. Para cada um: arquivo e linha, entrada concreta, resultado errado, resultado certo.
3. Algo aqui já existe no repositório com outro nome?
4. O que dá para apagar sem perder nada do pedido?
Não aponte estilo. Se não achou nada, diga isso. Não edite arquivos.
```

Não conte a ele por que você acha que está certo. Trate a resposta como hipótese: **reproduza** cada defeito antes de corrigir.

## Revisar o PR de outra pessoa

- A pergunta é se o código **fica melhor com a mudança**, e não se está perfeito. [oficial: Google]
- Comece pelo desenho, termine no detalhe, e diga o que você não examinou.
- Todo comentário diz a consequência. Preferência pessoal leva "detalhe:" e não segura o PR.
- Não entendeu? O código está obscuro. Peça para mudar o código, e não só a explicação no PR.

## O relato

```text
Feito: o que passou a acontecer, em uma ou duas frases.
Prova: comando ou cenário, e o resultado.
Não testado: o que falta, e como testar.
Notei e não mexi: arquivo:linha, o problema, o risco.
```

## Fontes

- Google, o que olhar numa revisão: https://google.github.io/eng-practices/review/reviewer/looking-for.html
- Google, mudanças pequenas: https://google.github.io/eng-practices/review/developer/small-cls.html
- SmartBear e Cisco: https://smartbear.com/learn/code-review/what-is-code-review/
- Bacchelli e Bird: https://microsoft.com/en-us/research/?p=164195
- Huang e outros: https://arxiv.org/abs/2310.01798
- Revisão em contexto separado: https://arxiv.org/abs/2603.12123
- Viés com a própria ação: https://arxiv.org/abs/2603.04582
- Recusa de código certo: https://arxiv.org/abs/2508.12358
- EvilGenie: https://arxiv.org/abs/2511.21654
- Yagni: https://www.martinfowler.com/bliki/Yagni.html
- Boas práticas do Claude Code: https://code.claude.com/docs/en/best-practices
