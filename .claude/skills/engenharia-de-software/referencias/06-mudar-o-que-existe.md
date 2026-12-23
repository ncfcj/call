# 06. Mudar o que existe

Para refatorar, mexer em código antigo, pagar dívida, migrar dados e decidir sobre reescrita.

## 1. Dois chapéus

Refatorar é mudar a estrutura **sem** mudar o comportamento, em passos pequenos e com os testes verdes.
Acrescentar função é mudar o comportamento. Use um chapéu por vez. [livro: Fowler] Beck leva isso ao
PR: estrutura de um lado, comportamento do outro. Um se revisa em um minuto, o outro pede atenção, e
misturados pedem atenção para tudo. [livro: Tidy First?]

Ordem que funciona: primeiro torne a mudança fácil, depois faça a mudança fácil.

- [ ] Há teste cobrindo o que não pode mudar. Senão, vá à seção 3.
- [ ] Cada passo compila e passa. Se se perder, volte ao último verde em vez de consertar no escuro.
- [ ] A refatoração serve a uma mudança real ou a um trecho em que se mexe sempre.

**Quando:** antes de uma mudança que não encaixa; ao entender algo que estava confuso; ao passar por uma
sujeira pequena; ao ver a mesma regra pela segunda vez, ou trechos só parecidos pela terceira.

**Quando não:** código feio que ninguém toca; perto de uma entrega arriscada; quando reescrever aquele
pedaço é mais fácil; quando não foi pedido e aumenta muito o PR. Neste caso, anote e proponha à parte.

## 2. Cheiros e remédios

O cheiro é uma pista, e não uma condenação. [livro: Refactoring, 2ª edição]

| Cheiro | Como aparece | Remédio usual |
|---|---|---|
| Nome misterioso | Precisa abrir para entender | Renomear |
| Conhecimento duplicado | A mesma regra em dois lugares | Extrair (capítulo 03, seção 7) |
| Função longa e confusa | Comentários separando blocos | Extrair por intenção |
| Mudança divergente | Um módulo muda por muitos motivos | Dividir |
| Cirurgia com espingarda | Um motivo muda muitos módulos | Juntar |
| Inveja de dados | Função que só usa dados de outro | Mover para perto dos dados |
| Dados que andam juntos | Os mesmos três parâmetros sempre | Criar um tipo |
| Obsessão por primitivos | `String` para e-mail, id, dinheiro | Criar um tipo |
| Condicional repetido | O mesmo `match` em vários lugares | Um lugar só, ou polimorfismo |
| Dado global ou mutável | Alguém mudou, não se sabe quem | Encapsular, reduzir o alcance |
| Generalidade especulativa | Gancho que só o teste usa | Apagar |
| Corrente de chamadas | `a.b().c().d()` | Pedir a quem sabe |
| Intermediário | Só repassa | Remover |
| Comentário que desculpa | Explica código confuso | Clarear o código |

## 3. Código sem teste

Feathers define código legado como código sem testes. [livro] O dilema: para mudar com segurança é
preciso testar, e para testar é preciso mudar. A saída:

1. Ache o ponto da mudança.
2. Ache onde dá para observar o efeito.
3. Quebre a dependência que impede o teste, com a menor edição possível.
4. Escreva **testes de caracterização**: registram o que o código **faz hoje**, certo ou errado.
5. Faça a mudança e refatore.

- [ ] **Emenda:** um lugar onde dá para trocar o comportamento sem editar ali. É onde o teste entra.
- [ ] **Brotar:** escreva a lógica nova separada e testada, e chame-a do código antigo.
- [ ] **Embrulhar:** renomeie o antigo, e o novo com o nome original chama o antigo mais o acréscimo.
- [ ] **Rascunho:** refatore à vontade só para entender, e descarte tudo.
- [ ] Achou bug durante a caracterização? Alguém pode depender dele. Anote e decida à parte.
- [ ] `git log` e `git blame` do trecho lidos. Linha estranha costuma ter história.

## 4. Dívida técnica

A metáfora é de Cunningham. O **principal** é o custo de arrumar; os **juros**, o esforço a mais em cada
mudança. Juros só correm onde se mexe, e por isso trecho ruim e parado pode ficar. [livro: Fowler]

| | Imprudente | Prudente |
|---|---|---|
| **De propósito** | "Não dá tempo de desenhar" | "Lançamos assim e arrumamos depois, sabendo o custo" |
| **Sem querer** | "O que é separação em camadas?" | "Agora sabemos como deveria ter sido" |

- [ ] Onde ela cobra juros? Veja quais arquivos mudam mais e onde os bugs se repetem.
- [ ] Pague aos poucos, junto do trabalho que passa por ali.
- [ ] Dívida assumida tem registro: o que falta, o que ela causa e o sinal de que chegou a hora.
- [ ] **Janela quebrada:** defeito pequeno visto e deixado convida ao próximo. Conserte, ou registre que foi
      visto. [livro: Pragmatic Programmer]
- [ ] Segurança e perda de dados não são dívida. São defeito: conserte.

## 5. Mudança paralela: acrescenta, migra, remove

Para tudo que tem quem dependa: API, formato, coluna, protocolo, configuração. [prática: Sato, no site do Fowler]

1. **Acrescenta** o novo ao lado do antigo. Nada quebra.
2. **Migra** quem usa, aos poucos, medindo quem ainda está no antigo.
3. **Remove** o antigo.

- [ ] Cada fase é publicada sozinha e pode ser desfeita sozinha.
- [ ] A versão N do código funciona com o banco N e N+1. Durante a publicação, os dois convivem.
- [ ] Sabemos medir quando o antigo deixou de ser usado, inclusive em app instalado.
- [ ] A terceira fase tem dono e condição escrita. Parar no meio é o pior estado: dois sistemas para
      manter.

**Mudança no banco**
- [ ] Coluna nova aceita nulo ou tem padrão. Mudança que só acrescenta quase sempre pode ser desfeita.
- [ ] Renomear ou trocar o tipo não cabe em uma publicação, se for preciso poder voltar:

| Publicação | Banco | Código | Voltar é seguro porque |
|---|---|---|---|
| 1. Acrescenta | Cria a coluna nova; gatilho ou código **grava nas duas** | Lê a antiga | A antiga continua completa |
| 2. Copia | Preenche as linhas velhas, em lotes, e confere a contagem | Lê a antiga | Idem |
| 3. Troca | Nada | Lê a nova, ainda grava nas duas | A antiga continua atualizada |
| 4. Remove | Tira o gatilho e a coluna antiga | Só conhece a nova | Não é: por isso vem versões depois |

- [ ] **Sem escrita dupla há perda de dados:** entre copiar e trocar, a versão antiga segue gravando só na
      coluna velha. As linhas novas ficam vazias, e ninguém avisa.
- [ ] Índice, chave estrangeira, `NOT NULL`, `CHECK`, gatilho e visão ligados à coluna antiga têm equivalente
      na nova.
- [ ] Migração que roda na subida do servidor: a versão **anterior** ainda sobe com o banco já migrado?
      Algumas ferramentas recusam uma migração que não conhecem. Ensaie a volta, e não só a ida.
- [ ] Preencher em lotes, sem travar a tabela. Ensaiar numa cópia com volume real.
- [ ] Cópia de segurança **restaurada** num teste. Cópia nunca restaurada é esperança.
- [ ] Apagar dado é a última etapa, versões depois.

## 6. Reescrever ou evoluir

Brooks alerta para o **efeito do segundo sistema**: depois do primeiro, enxuto, vem a tentação de pôr
tudo o que ficou de fora. [livro] A reescrita também perde o conhecimento que só existia nos remendos do
antigo, enquanto o antigo continua recebendo mudanças.

Evoluir é o padrão. Reescrever faz sentido quando a base impede o objetivo, e não quando é só feia:

- [ ] O limite está provado com medição ou tentativa, e não com desgosto.
- [ ] A lista do que o atual faz **sem ninguém pedir** foi escrita.
- [ ] Dá para trocar por fatias, com o antigo no ar, em vez de virada única.
- [ ] Os dois convivem atrás da mesma interface, com uma chave para voltar.
- [ ] O critério de "empatou com o antigo" é medido, e veio antes do começo.
- [ ] Nada de função nova na reescrita até empatar.
- [ ] Há data para reavaliar e desistir.

O próprio Brooks reviu, vinte anos depois, o conselho de planejar jogar o primeiro fora: disse que era
simplista, por supor a cascata, e passou a defender o crescimento incremental. [livro]

## 7. Apagar

- [ ] Código morto sai. O git lembra.
- [ ] Antes de apagar: chamadores, configuração, script, versão antiga do app, documentação.
- [ ] Função pouco usada também custa. Meça o uso e proponha a remoção a quem decide.
