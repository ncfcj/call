# 03. Módulos e dependências

Para criar, dividir ou juntar módulos, crates, interfaces e APIs. Estilos de sistema e escala ficam
na skill de arquitetura.

## 1. O que é complexidade

Ousterhout define complexidade como tudo na estrutura do sistema que o torna difícil de entender e
de mudar, com três sintomas: [livro]

- **Amplificação da mudança:** uma alteração simples pede edição em muitos lugares.
- **Carga cognitiva:** é preciso saber demais para mexer com segurança.
- **O que não se sabe que não se sabe:** nada avisa que aquele outro arquivo também precisava mudar.
  É o pior dos três, porque só aparece como bug.

As causas são **dependências** e **obscuridade**. Brooks separa a complexidade essencial da
acidental; Moseley e Marks apontam o estado mutável como a maior fonte da acidental, seguido do
controle de fluxo e, por último, do volume de código. [livro]

## 2. O critério para dividir

Parnas mostrou em 1972 que dividir pelos passos do processamento (lê, transforma, ordena, imprime)
espalha as decisões por todos os módulos. O critério melhor: liste as decisões difíceis ou que podem
mudar, e dê a cada módulo uma para esconder. [clássico]

- [ ] Liste o que pode mudar: formato, biblioteca, política, fornecedor, plataforma, limite.
- [ ] Cada item da lista mora em **um** módulo.
- [ ] O nome do módulo diz o que ele esconde, e não em que etapa roda.
- [ ] Dá para explicar o módulo em uma frase sem usar "e".

**Quando juntar.** Dividir também custa. Junte se os dois pedaços compartilham a mesma informação, se
são sempre usados juntos, se um não se entende sem o outro ou se juntar deixa a interface mais
simples. [livro: Ousterhout]

## 3. Módulo profundo

O valor de um módulo é o que ele faz menos o que é preciso saber para usá-lo. **Profundo**: interface
pequena, muito trabalho por trás. **Raso**: a interface dá quase tanto trabalho quanto o conteúdo.

- [ ] O caso comum se faz com uma chamada, sem configurar nada.
- [ ] A dificuldade fica do lado de dentro. É melhor o módulo sofrer que todos os que o chamam.
- [ ] A interface inclui o que não está na assinatura: ordem das chamadas, quem libera, qual thread,
      quanto demora, que erros. Isso está documentado?
- [ ] Parâmetro de configuração só existe se quem chama sabe escolher melhor que o módulo.

**Sinais ruins** [livro: Ousterhout]

| Sinal | O que fazer |
|---|---|
| Método que só repassa a chamada | Remova a camada, ou dê a ela um trabalho |
| A mesma decisão em dois módulos | Junte ou extraia a decisão |
| Módulos na ordem de execução | Divida por conhecimento |
| Uso comum obriga a conhecer o raro | Padrões sensatos; separe o avançado |
| Código geral com caso especial no meio | Empurre o especial para quem chama |
| Nome difícil de escolher | Redefina a responsabilidade |
| Documentação comprida para explicar | Simplifique o desenho, não o texto |

## 4. Direção das dependências

A regra da *Clean Architecture*: a dependência no código-fonte aponta para dentro, para as regras do
negócio. O de dentro não cita nada do de fora: nem banco, nem framework, nem tela. O que cruza a
fronteira são estruturas simples, no formato que serve a quem está dentro. [livro]

O ganho é prático: testar a regra sem subir nada, e trocar a borda sem mexer na regra.

- [ ] A regra de negócio compila e é testada sem banco, rede ou tela.
- [ ] Quando a regra precisa de algo de fora, ela define a interface, e o de fora implementa.
- [ ] A linha do banco não é o objeto do domínio nem o JSON da API, **quando** os três mudam por
      motivos diferentes. Se são iguais e mudam juntos, um tipo só basta.
- [ ] Cada caso de uso (o que a pessoa faz no sistema) tem um lugar achável pelo nome.
- [ ] O que é difícil de testar (tela, driver, rede) fica fino e sem decisão. A decisão vai para o lado que se
      testa: é o "objeto humilde".
- [ ] Banco, framework e transporte podem ser escolhidos depois? Então adie.
- [ ] Um lugar só monta tudo (o `main`), e só ele conhece as implementações concretas.

**Versão mais barata: núcleo funcional, casca imperativa.** As decisões ficam em funções puras, que
recebem dados e devolvem dados. Uma casca fina lê, chama e grava. Costuma dar a maior parte do ganho
sem criar interface nenhuma. Comece por ela.

**Quanto usar**

| Situação | Dose |
|---|---|
| Script, protótipo, cadastro simples | Nenhuma camada |
| Regras de verdade, um app | Núcleo puro e casca |
| Biblioteca central que pode ser trocada | Interface nossa só nessa borda |
| Várias entradas (app, API, tarefa) para as mesmas regras | Camadas com a regra das dependências |

Uma interface com uma implementação só, sem fronteira de teste ou de troca, é custo sem retorno.

## 5. SOLID sem dogma

| Princípio | Leitura útil | Exagero comum |
|---|---|---|
| Responsabilidade única | Um módulo responde a um só grupo de interessados, isto é, tem um só motivo para mudar | Classe de um método só |
| Aberto e fechado | Onde a variação é **conhecida**, acrescentar caso não mexe no que funciona | Ponto de extensão para variação imaginada |
| Substituição de Liskov | Toda implementação cumpre o contrato inteiro, com erros e efeitos | Método que devolve "não suportado" |
| Segregação de interfaces | Quem usa não depende do que não usa | Uma interface para cada método |
| Inversão de dependência | A regra define a interface; o detalhe implementa | Interface para tudo |

## 6. Coesão e acoplamento entre componentes

Para decidir o que vai em cada crate ou pacote. [livro: Clean Architecture]

- **Fechamento comum:** o que muda junto fica junto.
- **Reuso comum:** não obrigue ninguém a depender do que não usa.
- **Reuso e lançamento:** o que é reutilizado é versionado como uma coisa só.

As três puxam para lados diferentes. No começo, vale mais a primeira (facilidade de mudar). Quando
outros passam a depender, crescem as outras duas.

- [ ] **Ortogonalidade:** mudar uma coisa obriga a mexer em outra sem relação com ela? Estão acopladas sem
      precisar. [livro: Pragmatic Programmer]
- [ ] **Sem ciclos** entre componentes. Para quebrar um: extraia o que os dois usam, ou inverta uma
      das dependências.
- [ ] **Dependa do que é mais estável.** Instabilidade `I = Ce / (Ca + Ce)`, com `Ce` as dependências
      que saem e `Ca` as que chegam. 0 é muito usado e difícil de mudar; 1 é livre para mudar.
- [ ] **O estável é abstrato.** Muito usado e cheio de detalhe concreto é onde dói. A distância da
      linha ideal é `D = |A + I - 1|`, com `A` a fração de tipos abstratos.
- [ ] Use os números para achar o caso estranho, não como meta. Um crate de tipos de protocolo é
      concreto e muito usado de propósito: o remédio ali é compatibilidade, não abstração.

**Lei de Conway:** o desenho tende a copiar a comunicação de quem o faz. Com agentes em paralelo, vale
o mesmo: divida o trabalho nas fronteiras dos módulos, ou as fronteiras vão surgir onde o trabalho
foi dividido.

## 7. Duplicação e abstração

DRY fala de **conhecimento** duplicado, e não de texto parecido. Duas funções iguais que mudam por
motivos diferentes não são duplicação; a mesma regra escrita de dois jeitos é. [livro: Pragmatic
Programmer]

- [ ] Se a regra mudar, os dois lugares **têm de** mudar juntos? Só então unifique.
- [ ] São só parecidos, sem saber se mudam juntos? Espere a terceira vez. A mesma regra em dois lugares se
      unifica já na segunda.
- [ ] A abstração tem nome no domínio, ou é só "o pedaço em comum"?
- [ ] Já ganhou parâmetros e condicionais para cada chamador? Desfaça: copie de volta em cada um,
      apague o que cada um não usa e só então procure a forma certa. Metz: duplicar custa menos que a
      abstração errada. [livro]

## 8. Contratos e compatibilidade

**Lei de Hyrum:** com usuários suficientes, todo comportamento observável vira dependência de alguém,
prometido ou não. [prática] Inclui ordem dos resultados, texto do erro e tempo de resposta.

- [ ] Exponha o mínimo. Tornar público é fácil; voltar atrás não é.
- [ ] Quem está em versão antiga? App instalado, agente, script, dado gravado, mensagem na fila.
- [ ] Campo novo é opcional para quem lê. Quem lê ignora campo que não conhece.
- [ ] Campo existente **não muda de tipo nem de sentido**. Quem é antigo não tem como saber. Crie outro campo,
      ou negocie a versão na abertura da conexão, com o servidor falando as duas até a antiga sumir.
- [ ] Ignorar o desconhecido em silêncio protege contra o evento novo e **esconde** a quebra do que mudou.
      Conte ou registre o que foi descartado.
- [ ] Enum que atravessa a rede tem um caso para valor desconhecido.
- [ ] Mudança incompatível segue o capítulo 06: acrescenta, migra, remove.
- [ ] Há teste com mensagem ou arquivo da versão **anterior**, guardado como exemplo.
- [ ] Repetir a chamada é seguro? Rede falha depois de o servidor executar. Use identificador da
      operação onde repetir causaria dano.

## 9. Revisar um desenho em cinco perguntas

1. Que mudança provável este desenho deixa barata? E qual deixa cara?
2. O que alguém novo precisa saber para mexer aqui sem quebrar nada?
3. O que acontece quando cada dependência externa falha ou demora?
4. O que dá para apagar e o desenho ainda funciona?
5. Como ele começa pequeno? Lei de Gall: sistema complexo que funciona nasceu de um simples que
   funcionava. [livro]
