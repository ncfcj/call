# Passos 1 e 2: contexto e busca

As marcas entre colchetes, como [F1], apontam para [fontes.md](fontes.md).

- [Por que perguntar antes](#por-que-perguntar-antes)
- [O que vale uma pergunta](#o-que-vale-uma-pergunta)
- [Como perguntar](#como-perguntar)
- [Perguntas por tipo de tarefa](#perguntas-por-tipo-de-tarefa)
- [Como procurar o que já existe](#como-procurar-o-que-já-existe)
- [Reaproveitar ou escrever separado](#reaproveitar-ou-escrever-separado)

## Por que perguntar antes

Pólya já punha "entender o problema" como o primeiro dos quatro passos para resolver qualquer um, com um teste simples: diga o problema com as suas palavras [F1].

Agentes de código têm uma falha conhecida aqui. Num estudo com tarefas de propósito incompletas, os modelos quase nunca perguntavam sem serem instruídos a isso, mesmo quando faltava muita informação. Com a possibilidade de perguntar, o resultado melhorou em até 74% em relação a trabalhar sem perguntas [F2]. O mesmo estudo mostra **quais** perguntas ajudam: as específicas, sobre comportamento. Perguntas vagas, ou sobre detalhes que estavam no código, acrescentam pouco. O melhor caminho foi explorar primeiro e perguntar só o que não dá para descobrir.

## O que vale uma pergunta

Antes de perguntar, passe por estes filtros:

1. **Eu consigo descobrir?** Código, documentação, histórico, log, um teste rápido.
2. **Respostas diferentes geram códigos diferentes?** Se não, a pergunta não importa.
3. **Errar custa caro?** Refazer um texto custa minutos. Migrar dados errados pode não ter volta.

Pergunta que passa nos três é obrigatória. A que só falha no terceiro vira uma escolha sua, declarada.

Sinais de que falta perguntar:

- o pedido diz "melhorar", "arrumar" ou "deixar mais rápido", sem dizer como se mede;
- dá para ler de dois jeitos, e você já escolheu um sem perceber;
- o pedido traz uma solução ("põe um cache"), e o problema não aparece;
- o pedido contradiz uma decisão registrada;
- você está prestes a escrever um valor, prazo, limite ou texto que ninguém informou.

## Como perguntar

- **Tudo numa rodada**, da mais importante para a menos. Mais de quatro perguntas costuma indicar que faltou explorar, ou que a tarefa são duas.
- **Com opções**, a recomendada primeiro, e a consequência de cada uma na vida de quem usa.
- **Na língua do usuário**, sem nome interno de tipo ou módulo.
- **Com o que você já sabe**, para mostrar que procurou.

| Fraca | Forte |
|---|---|
| "Como você quer que funcione?" | "Quando a pessoa está sem internet, a mensagem: A) fica na fila e sai quando a rede volta (recomendo), ou B) mostra erro na hora?" |
| "Pode dar mais detalhes?" | "O travamento acontece ao abrir a tela de alguém ou durante? No log só aparece a abertura." |
| "Uso `HashMap` ou `BTreeMap`?" | Não pergunte. É decisão técnica sua |

Se não há nada a perguntar, escreva o entendimento em duas ou três linhas e siga: "Entendi que X passa a fazer Y quando Z. Não mexo em W."

## Perguntas por tipo de tarefa

Use como lista de lembretes. A maioria se responde lendo.

**Funcionalidade nova**
- Quem usa, em que momento, e o que faz hoje sem ela?
- Como é o caso normal, um caso de borda e um de falha?
- O que acontece com quem não atualizar o app?
- O que fica de fora?

**Trocar um nome "em todo lugar"**
- O nome sai do programa (rede, banco, arquivo, tela)? Então é contrato, e não só nome.
- Entram o código, os testes, os scripts e a documentação atual. Registro histórico, como spec e issue já encerradas, fica como está.

**Bug**
- O que aconteceu, o que era esperado, em que versão e desde quando?
- Dá para reproduzir? Acontece sempre ou às vezes? Com todos ou com uma pessoa?
- O que mudou entre a última vez que funcionou e agora?
- A causa que você imagina explica **todos** os sintomas?

**Desempenho**
- O que está lento para quem usa, e qual número seria bom?
- Qual é a medição de hoje? Sem ela, meça antes de mudar.

**Refatoração**
- Qual mudança futura fica mais fácil? Sem resposta, talvez não valha a pena.
- O comportamento de hoje está coberto por testes?

**Remoção**
- Por que isso foi criado? Procure no histórico antes de concluir que não serve [F3].
- Quem ainda depende disso, contando versões antigas instaladas?

## Como procurar o que já existe

Código gerado com ajuda de IA tende a repetir o que já existe. A GitClear, analisando 623 milhões de mudanças entre 2023 e 2026, relata 81% mais blocos duplicados, enquanto o código movido, sinal de refatoração, caiu de 21% das linhas alteradas em 2022 para 3,8% em 2026 [F4]. É o relatório de uma empresa que vende análise de código e mostra uma tendência, não a causa. Mas basta para justificar cinco minutos de busca.

Uma busca só, pelo nome que **você** daria, não prova que não existe. Varie:

1. **Nome e sinônimos.** "Espera entre tentativas" pode ser `backoff`, `retry`, `reconnect` ou `next_delay`.
2. **Pelo dado.** Quem recebe ou devolve o tipo que você tem em mãos? Funções de texto e formato costumam morar perto dele.
3. **Pela borda.** Texto na tela, rota, nome do evento, coluna do banco, chave de configuração. Siga dali para dentro.
4. **Pelo irmão.** Ache uma funcionalidade parecida já pronta e veja o que ela usa.
5. **Pela biblioteca.** A padrão e as dependências já instaladas.
6. **Pelo tempo.** `git log -S'texto'` acha quando algo entrou ou saiu. Pode ter sido removido por um bom motivo.
7. **Pelo que está vindo.** PRs abertos, branches, specs e backlog.

Ache também **o lugar certo**: a regra que serve a dois programas mora no pedaço que os dois usam.

## Reaproveitar ou escrever separado

Duplicar conhecimento é ruim: a mesma regra em dois lugares muda num e é esquecida no outro. Mas duas funções parecidas podem ser regras diferentes que hoje coincidem. A pergunta que decide é: **quando uma mudar, a outra tem de mudar junto?**

- **Sim:** é a mesma regra. Um lugar só.
- **Não:** são duas. Deixe separadas.
- **Não sei:** deixe duplicado e espere o terceiro caso. "Duplicação é uma dica, não uma ordem" [F5].

Cuidado com a abstração que quase serve. O caminho ruim é conhecido: aparece um caso novo, alguém acrescenta um parâmetro e um `if`, e isso se repete até ninguém entender a função. Para sair, volte atrás: copie o código para cada chamada, apague o que cada uma não usa e só então procure o que é comum de verdade [F6].
