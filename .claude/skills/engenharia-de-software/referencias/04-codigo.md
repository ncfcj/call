# 04. Código

Para escrever código que se lê, falha bem e resiste ao uso real. Idiomas e desempenho do Rust ficam
na skill de Rust; aqui está o que vale em qualquer linguagem.

## 1. Nomes

- [ ] Diz **o que é** ou **o que faz**, na língua do domínio. `dados`, `info`, `gerente` e `util` não
      dizem nada.
- [ ] Preciso o bastante para um uso errado soar errado.
- [ ] Unidade no nome ou no tipo: `prazo_ms`, `Duration`. Número solto é bug esperando.
- [ ] Booleano é uma afirmação positiva: `conectado`, e não `nao_desconectado`.
- [ ] Mesma palavra para o mesmo conceito em todo lugar (capítulo 02, linguagem ubíqua).
- [ ] Tamanho proporcional ao alcance: `i` num laço de três linhas, nome completo no que é público.
- [ ] Nome ruim se corrige agora. Renomear com a ferramenta é barato; conviver com ele não é.

## 2. Funções

- [ ] Faz uma coisa no nível de abstração do nome dela.
- [ ] Quem lê entende sem abrir as funções que ela chama. Se precisa abrir todas, a divisão atrapalhou.
- [ ] Consulta não altera; comando altera. Uma função com nome de consulta não tem efeito escondido.
- [ ] Sem parâmetro booleano que escolhe entre dois comportamentos: são duas funções, ou um enum.
- [ ] Muitos parâmetros que andam juntos viram um tipo.
- [ ] Os casos de exceção saem cedo, e o caminho principal fica sem recuo.

Tamanho é consequência. Martin defende funções muito curtas; Ousterhout mostra que quebrar demais cria
pedaços que só se entendem juntos. [contestado, capítulo 09] O teste é a leitura, e não a contagem.

## 3. Comentários

- [ ] Explicam o que o código **não consegue** dizer: o porquê, a unidade, o limite, a armadilha, a
      origem de um número, o link do bug da biblioteca.
- [ ] O que é público documenta o contrato: o que promete, o que exige, que erros devolve.
- [ ] Não descrevem a mudança ("agora usa X"): isso é do commit.
- [ ] Contorno provisório diz a condição para sair ("remover quando a versão Y corrigir Z").
- [ ] Ao mudar o código, o comentário ao lado foi relido. Comentário errado é pior que nenhum.

## 4. Tipos e validação

**Interprete, não apenas valide.** Um validador confere e joga fora o que descobriu. Um interpretador
devolve um tipo que **prova** a conferência, e o resto do código não precisa desconfiar. O oposto é a
validação espalhada, em que o programa já agiu sobre metade da entrada quando acha o erro na outra
metade. [prática: Alexis King]

- [ ] Entrada externa (rede, arquivo, usuário, variável de ambiente) vira tipo do domínio **na borda**.
- [ ] Tudo é conferido antes do primeiro efeito.
- [ ] Estado impossível não se escreve: um enum com dados no lugar de três booleanos e dois opcionais.
- [ ] Ids de coisas diferentes têm tipos diferentes.
- [ ] Limites explícitos na entrada: tamanho, quantidade, profundidade, taxa.
- [ ] Conversão numérica que pode estourar ou perder valor é tratada.

## 5. Erros

Num estudo de 198 falhas em cinco sistemas distribuídos, 92% das falhas **catastróficas** vieram do
tratamento errado de erros que o programa já tinha sinalizado, e 77% das falhas estudadas podiam ser
reproduzidas com teste de unidade. O verificador que os autores criaram procurava só três coisas: tratador vazio ou que
só escreve no log, tratador com "TODO" e captura genérica que derruba o sistema. [estudo: Yuan e outros, OSDI 2014]

Primeiro, classifique:

| Tipo | Exemplo | Resposta |
|---|---|---|
| Esperado | Senha errada, arquivo inexistente | Parte do retorno; a pessoa vê uma mensagem útil |
| Passageiro | Rede caiu, servidor ocupado | Tentar de novo com espera crescente, sorteio e limite |
| Defeito nosso | Índice fora, invariante quebrado | Parar cedo e alto, com contexto para o diagnóstico |
| Ambiente | Disco cheio, sem permissão, configuração ausente | Falhar na partida, dizendo o que corrigir |

- [ ] Nenhum erro engolido. Ignorar de propósito pede comentário com o motivo.
- [ ] O contexto acompanha: o que se tentava, com qual id, e a causa original.
- [ ] A mensagem para a pessoa diz o que aconteceu e o que fazer. O detalhe técnico vai para o log.
- [ ] Repetir só o que é seguro repetir. Repetição em várias camadas multiplica: escolha uma.
- [ ] Falhou no meio: o que ficou feito? Desfaça, complete depois ou deixe seguro para repetir.
- [ ] O caminho de erro foi **executado** num teste.
- [ ] Melhor ainda: mude a definição para o erro não existir. "Garantir que está apagado" não falha se
      já estava apagado. [livro: Ousterhout]

**Contratos.** Deixe claro o que a função exige, o que garante e o que se mantém. Use asserção para o
que "não pode acontecer", nunca para entrada de usuário. Quebrar cedo vale mais que seguir com estado
corrompido. [livro: Pragmatic Programmer] Num processo que atende muitas pessoas, isole a quebra na
requisição ou na sala, para não derrubar as outras.

## 6. Estado

- [ ] Uma fonte de verdade para cada fato. O resto é derivado, ou é cache com regra de invalidação.
- [ ] Um dono por estado mutável. Os outros pedem ou recebem cópia.
- [ ] Transições explícitas: que estados existem, e o que leva de um a outro?
- [ ] Mensagem atrasada, repetida ou fora de ordem não corrompe. Ex.: resposta de uma busca antiga
      chegando depois da nova.
- [ ] Reinício no meio: o que se perde e como volta?

## 7. Concorrência e recursos

- [ ] A alternativa sem estado compartilhado foi considerada: mensagem, dono único, dado imutável.
- [ ] Conferir e depois agir é uma operação só? Senão, algo muda no meio.
- [ ] Travas sempre na mesma ordem, por pouco tempo, nunca segurando enquanto espera a rede.
- [ ] Toda espera externa tem prazo. O prazo de fora é maior que o de dentro.
- [ ] Dependência que falha sem parar deixa de ser chamada por um tempo (disjuntor), e a falha dela não consome
      os recursos do resto (anteparo). [livro: Release It!]
- [ ] Toda fila tem limite, e está decidido o que acontece quando enche: esperar, recusar, descartar o
      mais velho. Fila sem limite é vazamento com outro nome.
- [ ] Toda tarefa iniciada tem dono, forma de parar e alguém que veja se ela morreu.
- [ ] Cancelar no meio deixa tudo consistente.
- [ ] O que cresce com o tempo (log, cache, histórico, tabela) tem quem limpe.

## 8. Desempenho

A frase de Knuth costuma ser citada pela metade. Ele diz para esquecer as pequenas eficiências em uns
97% dos casos e **não** deixar passar a oportunidade nos 3% críticos, e avisa que a intuição sobre quais
são eles costuma falhar. [clássico] Conclusão: meça para achar os 3%.

- [ ] Há meta com número, e uma medição do estado atual no cenário real.
- [ ] O gargalo foi achado com ferramenta, na versão otimizada do programa.
- [ ] Primeiro faça menos (algoritmo, consulta, cópia, chamada); depois faça mais rápido.
- [ ] Estime a ordem de crescimento: o que acontece com 10 e 100 vezes mais dados?
- [ ] Medido de novo depois, mesmo cenário, com variação entre repetições. Sem ganho claro, desfaça.
- [ ] Olhe o pior caso e os percentis altos, e não só a média.

Escolha de estrutura de dados e de formato que atravessa todo o sistema não é "otimização prematura":
é desenho, e custa caro mudar depois.

## 9. Segurança no dia a dia

Os princípios de Saltzer e Schroeder, de 1975, continuam sendo a melhor lista curta. [clássico]

- [ ] **Negar por padrão:** o esquecimento resulta em acesso negado.
- [ ] **Conferir sempre:** cada acesso a cada objeto, no servidor. Esconder o botão não é permissão.
- [ ] **Privilégio mínimo:** processo, chave, usuário do banco e token só com o necessário.
- [ ] **Simplicidade:** o mecanismo cabe na cabeça de quem revisa.
- [ ] **Desenho aberto:** a segurança depende da chave, e não de ninguém saber como funciona.
- [ ] **Separação:** o que é grave pede duas condições.
- [ ] **Pouco compartilhado** entre quem não confia um no outro.
- [ ] **Fácil de usar certo**, ou as pessoas vão contornar.

E na prática:
- [ ] Quem ganharia com o abuso disto, por onde entraria e o que perderíamos? Três linhas antes de desenhar.
- [ ] Id que vem do cliente é conferido contra quem está logado.
- [ ] SQL, shell, HTML e caminho de arquivo nunca montados por concatenação de texto externo.
- [ ] Criptografia e senha com biblioteca consagrada, sem invenção própria.
- [ ] Segredo fora do código, do log, da mensagem de erro e do histórico do git. Vazou: troque a chave,
      porque apagar não basta.
- [ ] Limite de tentativas no que é público.
- [ ] Coletar e guardar só o dado pessoal necessário, pelo tempo necessário.

## 10. Registro para diagnóstico

- [ ] Pelo log, dá para responder "o que houve com esta pessoa às 21h40" sem publicar versão nova?
- [ ] Cada linha tem quando, onde, id para correlacionar e o número que importa.
- [ ] Registre mudança de estado e decisão, e não cada volta do laço.
- [ ] Sem segredo nem conteúdo privado.
- [ ] Nível de erro só para o que alguém precisa olhar. Log que sempre grita ninguém lê.
