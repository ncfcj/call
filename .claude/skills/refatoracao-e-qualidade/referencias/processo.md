# Refatorar com segurança

## O que é, e o que não é

Refatorar é mudar a estrutura interna para ficar mais fácil de entender e mais barato de mudar, **sem mudar o comportamento que se observa**. [livro: Fowler] Reescrever, trocar de biblioteca e "aproveitar para corrigir" são outras coisas, com outro risco.

O que conta como comportamento? O que alguém de fora percebe: resultado, erro, ordem, formato gravado, tempo quando importa, texto de log que alguém procura. Com usuários suficientes, tudo o que se observa vira contrato para alguém. É a lei de Hyrum. [livro: *Software Engineering at Google*]

**Dois chapéus.** Ou você acrescenta função, ou refatora. Troque quantas vezes quiser, mas use um por vez. [livro] Na prática: commits separados. Se o teste cai, você sabe qual dos dois quebrou.

## Quando

| Momento | O que fazer |
|---|---|
| **Antes** de uma função nova, quando o código não a recebe bem | Primeiro facilite a mudança, depois faça a mudança |
| **Enquanto entende** um trecho confuso | Grave no código o que descobriu: nome, extração |
| **Depois** que funcionou | Limpe o que a pressa deixou. É a revisão final |
| **De passagem**, num arquivo que vai mudar de qualquer jeito | Só se for pequeno e perto. O resto, anote |
| **Planejado**, numa parte grande | Em etapas, com a main sempre publicável |

**Não refatore** quando:
- o código funciona e ninguém vai mexer nele;
- vai ser apagado ou trocado logo;
- não há como provar que nada mudou, e o risco é maior que o ganho;
- o pedido é um conserto urgente: conserte, e anote a dívida;
- reescrever do zero sai mais barato e o trecho é pequeno e bem coberto por teste.

Kent Beck chama a arrumação pequena de *tidying* e propõe quatro respostas para "quando": antes, depois, mais tarde e nunca. "Nunca" é resposta legítima. [livro]

**Refatorar também quebra.** Numa análise de 100 projetos Apache, mudança com refatoração teve cerca de duas vezes mais chance de se ligar a um conserto futuro no mesmo arquivo, e só 1,13 vez olhando linha por linha. Dos 384 casos lidos à mão, a refatoração era a culpada em 38%. Extrair classe ou subclasse, e mover combinado com extrair, trazer para dentro ou renomear, foram as mais arriscadas. Só extrair e só renomear ficaram abaixo da média. [estudo: Di Penta e outros, 2020] A lição é a mesma dos livros: um passo por vez.

## Em commits e PRs

- Commit de estrutura: "não muda comportamento", e é verdade.
- Commit de comportamento: pequeno, com teste.
- Refatoração grande ganha PR próprio, antes do da função. O Google recomenda separar, e aceita que uma limpeza pequena vá junto. [oficial]
- Renomeação em massa ou formatação: sozinha, com o comando usado escrito no commit.
- Já misturou? Se é pequeno, siga e diga no PR. Se é grande, separe. Às vezes refazer sai mais limpo que desembaraçar.

## Sem teste: primeiro a fotografia

O caminho de Michael Feathers para código sem teste [livro]:

1. Ache onde precisa mudar.
2. Ache de onde dá para observar o efeito.
3. Quebre a dependência que impede o teste, com a menor mexida possível.
4. Escreva **testes de caracterização**.
5. Mude e refatore.

Teste de caracterização registra o que o código **faz**, e não o que deveria fazer. Escreva com um valor qualquer, rode, veja o resultado real e grave-o. Se o resultado parece errado, não conserte agora: alguém pode depender dele. Anote e pergunte.

**Costura** é um ponto em que se troca o comportamento sem editar ali: um parâmetro, um `trait`, um canal, um processo. Em Rust, a mais barata é passar o valor (a hora, o sorteio, a resposta) em vez de buscá-lo dentro.

Quando a lógica nova precisa entrar num lugar impossível de testar, **brote**: escreva-a numa função nova, com teste, e chame-a de lá. [livro]

**Comparar com o velho.** Para lógica pura, mantenha as duas versões por um momento e confira com entradas sorteadas:

```rust
use proptest::prelude::*;

fn velha(bytes: &[u8]) -> u32 {
    let mut soma = 0u32;
    let mut i = 0;
    while i < bytes.len() { soma = soma.wrapping_mul(31).wrapping_add(u32::from(bytes[i])); i += 1; }
    soma
}
fn nova(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0, |soma, &b| soma.wrapping_mul(31).wrapping_add(u32::from(b)))
}

proptest!(|(bytes in proptest::collection::vec(any::<u8>(), 0..200))| {
    prop_assert_eq!(velha(&bytes), nova(&bytes));
});
```

Para código que mexe com tela, som ou rede: grave a sequência de eventos ou os números do medidor antes, e compare depois.

## Mudar um contrato: expandir, migrar, contrair

Serve para protocolo, coluna do banco, API e assinatura muito usada. [artigo: Danilo Sato]

| Fase | Protocolo do Call | Banco |
|---|---|---|
| **Expandir** | Servidor aceita o campo novo e o velho; o novo é `Option` com `default` | Coluna nova, aceitando nulo |
| **Migrar** | Sai a versão do app que manda o novo; espera os velhos atualizarem | Escreve nas duas, copia as antigas, passa a ler da nova |
| **Contrair** | Servidor deixa de aceitar o velho | Apaga a coluna velha, em outra publicação |

O perigo está em nunca contrair: ficam dois caminhos para sempre. Anote, já na primeira fase, o que precisa ser verdade para a última.

## Trocar uma peça grande

**Ramo por abstração** [artigo: Fowler]: ponha uma interface na frente da peça velha, passe todos os clientes para ela, faça a peça nova atrás da mesma interface, troque aos poucos, apague a velha. No Nexus, a interface `Conexao` do `nexus-transporte` cumpre esse papel: duas bibliotecas WebRTC passaram pelo mesmo teste de contrato antes de uma delas sair (ADR 0001). [nosso]

**Método Mikado** [livro: Ellnestam e Brolund], quando cada mexida puxa outra:

1. Escreva o objetivo.
2. Tente direto. Anote o que quebrou: são os pré-requisitos.
3. **Desfaça.** O que vale é a anotação.
4. Pegue um pré-requisito sem dependências, faça, teste, integre.
5. Repita até o objetivo sair limpo.

Desfazer parece desperdício, e é o que evita ficar dias com o código sem compilar.

## Deu errado no meio

- Teste caiu e a causa não saltou aos olhos em poucos minutos: volte ao último commit verde e dê um passo menor.
- Achou um defeito antigo: termine ou desfaça a refatoração primeiro. O conserto vem depois, com teste.
- A refatoração cresceu além do pedido: pare, integre o que está inteiro e anote o resto.

## Prova de que nada mudou

- [ ] Os testes de antes passam **sem edição**. Teste editado numa refatoração é sinal de comportamento mudado, ou de teste preso à estrutura.
- [ ] Nenhum texto, formato, código de erro ou nome serializado mudou.
- [ ] Os alvos que o Linux não compila (Windows, Android) compilaram no CI.
- [ ] Caminho quente: medição de antes e depois.

## Fontes

- Definição: https://www.martinfowler.com/bliki/DefinitionOfRefactoring.html
- Fluxos de refatoração: https://martinfowler.com/articles/workflowsOfRefactoring/fallback.html
- *Tidy First?*, resumo de Henrik Warne: https://henrikwarne.com/2024/01/10/tidy-first/
- Refatoração e defeitos: https://arxiv.org/abs/2009.11685
- Passos de Feathers: https://agileinaflash.blogspot.com/2009/03/legacy-code-change-algorithm.html
- Costura: https://martinfowler.com/bliki/LegacySeam.html
- Expandir, migrar, contrair: https://www.martinfowler.com/bliki/ParallelChange.html
- Ramo por abstração: https://www.martinfowler.com/bliki/BranchByAbstraction.html
- Mikado, por Matthias Noback: https://matthiasnoback.nl/2021/02/refactoring-the-mikado-method/
- Google, mudanças pequenas: https://google.github.io/eng-practices/review/developer/small-cls.html
- Lei de Hyrum: https://abseil.io/resources/swe-book/html/toc.html (capítulo 1)
