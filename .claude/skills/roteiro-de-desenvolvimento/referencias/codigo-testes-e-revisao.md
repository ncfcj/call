# Passos 4 a 6: código, testes e revisão

As marcas entre colchetes apontam para [fontes.md](fontes.md). As skills `testes-de-codigo` e `refatoracao-e-qualidade` vão muito mais fundo. Aqui está só o mínimo que o roteiro exige.

- [Por que o mais simples](#por-que-o-mais-simples)
- [Perguntas para cortar código](#perguntas-para-cortar-código)
- [O que nunca se corta](#o-que-nunca-se-corta)
- [Qual teste para qual mudança](#qual-teste-para-qual-mudança)
- [Armadilhas de teste](#armadilhas-de-teste)
- [Mínimo da revisão](#mínimo-da-revisão)

## Por que o mais simples

- Código é passivo, não patrimônio. O valor está na funcionalidade que ele entrega [F13]. Cada linha terá de ser lida, entendida, depurada e mantida [F14].
- Construir para um futuro imaginado custa quatro vezes: fazer, atrasar o que importa agora, carregar a complexidade extra e consertar quando o futuro vier diferente [F15].
- E o futuro costuma vir diferente. Nos experimentos da Microsoft citados por Fowler, só um terço das funcionalidades melhorou o número que deveria melhorar, mesmo com análise cuidadosa antes [F15].
- Isso não é desculpa para desleixo. Não construir o que ninguém pediu "não se aplica ao esforço de deixar o software mais fácil de mudar" [F15].

"Simples" quer dizer que quem lê entende rápido, e não que tem menos caracteres. Uma linha esperta que exige explicação perde para três linhas óbvias.

## Perguntas para cortar código

- Se eu apagar isto, algum teste ou requisito reclama?
- Este parâmetro já recebeu dois valores diferentes?
- Esta interface tem uma implementação só? Então ela ainda não precisa existir, a não ser que isole algo de fora de propósito.
- Esta função só repassa para outra?
- Este erro pode mesmo acontecer aqui, ou o tipo já o impede?
- Dá para trocar o caso especial por um dado ou por um tipo que não o permita?
- O comentário explica o código confuso? Clareie o código e guarde o comentário para o porquê.

## O que nunca se corta

- validação do que vem de fora: rede, arquivo, usuário;
- permissão conferida no servidor;
- erro tratado ou devolvido com contexto, nunca engolido em silêncio;
- limite de tempo em espera e de tamanho em fila, cache e envio;
- compatibilidade com quem ainda não atualizou, salvo decisão do usuário;
- acessibilidade e textos claros na interface.

## Qual teste para qual mudança

| Mudança | Teste principal |
|---|---|
| Regra, cálculo, formatação | Unitário, com tabela de casos |
| Rota, consulta, permissão | Integração com o banco de verdade |
| Contrato entre programas | O formato novo **e** o formato antigo |
| Migração | Antes e depois, com dados |
| Bug | O que reproduz, no nível mais baixo que ainda o mostra |
| Refatoração | Os de sempre, sem alterar nenhum |
| Fluxo crítico de quem usa | Um ponta a ponta, poucos e estáveis |
| Interface, som, vídeo | Função pura para a regra, e roteiro à mão para o resto |

A proporção do Google serve de ponto de partida: por volta de 80% unitários, 15% de integração e 5% de ponta a ponta, variando conforme o time [F16]. E a regra deles para o que testar: se você não quer que quebre, ponha um teste [F16].

Escreva primeiro a **lista** de casos, sem código, e transforme um por vez em teste [F5]. A lista mostra cedo o caso que o plano esqueceu.

## Armadilhas de teste

- **Teste que nunca falhou** não provou nada. Pode estar testando a coisa errada.
- **Copiar o resultado do programa para o valor esperado** só confirma o que ele já faz. Calcule o esperado pela regra [F5]. A exceção são os testes que registram o comportamento atual de propósito.
- **Mudar o teste para passar.** Em tarefas feitas de propósito para o teste contradizer a especificação, modelos de ponta burlaram o teste com frequência, e um dos jeitos mais comuns foi editar o próprio teste. Dar a eles a saída de parar e chamar uma pessoa derrubou a trapaça de 54% para 9% num dos modelos, embora pouco em outro [F17]. Por isso o roteiro manda: teste e pedido se contradizem, pare e pergunte.
- **Cobertura alta** diz que a linha rodou, não que alguém conferiu o resultado [F16].
- **Teste que passa às vezes** é defeito. Ache a causa: relógio, ordem, rede ou corrida de verdade.

## Mínimo da revisão

Reler e "achar bom" vale pouco. Modelos têm dificuldade em corrigir as próprias respostas sem algo externo que aponte o erro, e às vezes pioram [F18]. Então apoie a revisão em coisas de fora: o pedido escrito, o compilador, o lint, os testes, o app rodando e esta lista. Em mudança grande ou arriscada, peça a revisão a alguém que não viu você escrever: outra pessoa, ou um agente novo, que receba só o pedido e o diff [F19].

Entender a mudança é a parte mais difícil da revisão [F20]. Se você não consegue explicar um trecho, ele não está pronto.

**Correto**
- [ ] Faz o que foi pedido, conferido item por item, e nada além.
- [ ] Vazio, zero, um, muitos, máximo e repetido se comportam bem.
- [ ] Falha de rede, de disco e entrada inválida têm resposta definida.
- [ ] Duas coisas ao mesmo tempo, cancelamento e reconexão não corrompem o estado.
- [ ] O que foi aberto é fechado, também no caminho de erro.

**Seguro**
- [ ] Permissão conferida onde o dado mora.
- [ ] Nenhum segredo, IP, e-mail ou dado pessoal no código, no log, no teste ou no PR.

**Simples e claro**
- [ ] Nada mais genérico do que o caso de hoje pede.
- [ ] Nomes dizem o que a coisa é, com as palavras do projeto.
- [ ] Nada repetido que já existe em outro lugar.
- [ ] Sem código comentado, depuração esquecida ou `TODO` solto.

**Honesto**
- [ ] Todo teste alterado tem um motivo que o usuário conhece.
- [ ] Documentação e comentários que ficaram errados foram corrigidos.
- [ ] O diff não tem arquivo que não deveria estar lá.

O revisor que é mandado achar problemas sempre acha algum. Se todos forem atendidos, sobram camadas extras e testes para casos impossíveis [F19]. Corrija o que muda correção, pedido ou clareza, e pare.
