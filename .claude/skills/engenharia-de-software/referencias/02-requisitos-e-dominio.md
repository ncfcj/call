# 02. Requisitos e domínio

Para entender um pedido, escrever a spec e modelar o assunto do software.

## 1. Descobrir o que é preciso

Brooks considera que a parte mais difícil de construir software é decidir com precisão o que
construir. [livro: No Silver Bullet] Quem pede raramente sabe de saída, e isso é normal: o *Pragmatic
Programmer* trata requisito como algo aprendido em ciclos de retorno, e não coletado. [livro]

- [ ] **Objetivo:** que situação deixa de existir quando isto estiver pronto?
- [ ] **Quem:** quem usa, quem é afetado sem usar e quem opera?
- [ ] **Exemplo concreto:** "a Ana faz X, vê Y". Um exemplo desfaz mais confusão que um parágrafo.
- [ ] **Bordas:** vazio, um, muitos, repetido, no meio de outra ação, sem rede, sem permissão, duas
      vezes ao mesmo tempo.
- [ ] **Falha:** o que a pessoa vê quando dá errado, e o que ela faz em seguida?
- [ ] **Fora do escopo:** o que alguém poderia esperar e não vai vir.
- [ ] **Qualidades com número:** "rápido" vira "abre em até 1 s no PC mais fraco que apoiamos".
- [ ] **Acesso:** dá para usar só com o teclado, com contraste suficiente e sem depender só de cor ou de som?
- [ ] **Aceite:** como a pessoa que pediu vai conferir, passo a passo.
- [ ] **Quem já tem o app instalado:** o que acontece com dados e versões antigas?

Quando o pedido tem duas leituras, siga a mais provável, diga qual foi e continue. Pergunte só
quando errar a leitura jogaria fora trabalho grande ou irreversível.

**Pedido de solução.** "Põe um cache aqui" é uma solução. Descubra o problema ("está lento ao abrir")
e confira se a solução o resolve. Se não resolver, diga antes de construir.

## 2. Vale a pena fazer?

Fowler lista quatro custos de construir algo antes da hora: construir, atrasar o que já daria
resultado, carregar a complexidade e consertar quando a previsão estava errada. Ele cita um estudo
da Microsoft em que só cerca de um terço das ideias testadas melhorou a métrica que mirava. [estudo, citado por ele]

- [ ] Alguém precisa disto **agora**, ou é previsão?
- [ ] Qual é a menor versão que já mostra se a ideia presta?
- [ ] Se for previsão: quanto custaria acrescentar depois? Se for quase o mesmo, espere.

YAGNI não é desculpa para código ruim. Refatorar, testar e automatizar a entrega não são "coisa para
o futuro": são o que permite adiar com segurança. [livro: Fowler]

**Exceção que importa:** algumas coisas são muito mais caras depois. Versão no protocolo e no formato
gravado, identificador estável, horário em UTC, modelo de permissão, privacidade e registro mínimo
para diagnóstico merecem ser pensados no começo.

## 3. Linguagem ubíqua

A ideia central do DDD: uma língua só, rigorosa, usada na conversa, na spec, no código, no banco e na
tela, dentro de um mesmo contexto. [livro: Evans]

- [ ] Dois nomes para a mesma coisa? Escolha um e corrija o outro.
- [ ] Um nome para duas coisas? São dois conceitos, talvez dois contextos.
- [ ] O nome do código faz sentido para quem usa o produto?
- [ ] O glossário do projeto tem o termo, com o que ele **não** é?
- [ ] Se a frase dita em voz alta com os nomes do código soa estranha, o modelo está errado.

## 4. DDD estratégico: onde estão as fronteiras

É a parte do DDD que mais rende, mesmo sem usar os padrões táticos.

**Tipos de subdomínio.** Principal (o diferencial: o melhor esforço vai aqui), de apoio (necessário,
simples) e genérico (login, pagamento, envio de e-mail: use pronto).

**Contexto delimitado.** O limite dentro do qual um modelo e as suas palavras valem. "Usuário" no
login (credencial) e no chat (apelido, presença) podem e devem ser modelos diferentes.

- [ ] Uma palavra muda de sentido ao cruzar uma linha? Ali há uma fronteira.
- [ ] Os dois lados mudam por motivos e em ritmos diferentes?
- [ ] Contexto **não** é sinônimo de serviço separado. Um módulo com interface clara já é fronteira.

**Relações entre contextos** [livro: DDD Reference]

| Relação | O que significa | Quando |
|---|---|---|
| Parceria | Os dois lados têm sucesso ou falham juntos | Mesma equipe, planejamento conjunto |
| Núcleo compartilhado | Um pedaço pequeno do modelo é dos dois | Só se for pequeno e bem testado |
| Cliente e fornecedor | Quem consome tem voz no plano de quem fornece | Equipes que cooperam |
| Conformista | Quem consome aceita o modelo do outro como é | Sem poder de negociar, e o modelo serve |
| Camada anticorrupção | Tradução do modelo de fora para o nosso | O modelo de fora é ruim, instável ou trocável |
| Serviço aberto e linguagem publicada | Um protocolo documentado para muitos | Vários consumidores |
| Caminhos separados | Não integrar | A integração custa mais que o benefício |
| Bola de lama | Modelos misturados, sem fronteira | Reconheça, cerque com uma camada anticorrupção e não deixe espalhar |

## 5. DDD tático: dentro da fronteira

Use onde há **regra de negócio**. Num cadastro simples, pesa sem retorno.

| Peça | Reconheça por | Cuidado |
|---|---|---|
| Entidade | Tem identidade que atravessa o tempo | Compare pelo id |
| Objeto de valor | Importa só o conteúdo; imutável | É o padrão: prefira a entidade só quando há identidade |
| Agregado | Grupo que precisa estar consistente junto, com uma raiz | Só a raiz é acessada de fora |
| Evento de domínio | Um fato que já aconteceu | Nome no passado, imutável |
| Serviço de domínio | Regra que não é de nenhuma entidade | Muitos deles é sinal de entidades vazias |
| Serviço de aplicação | Conduz um caso de uso: busca, chama a regra, grava | Não contém regra de negócio |
| Repositório | Guarda e busca agregados inteiros | Não é uma função para cada consulta de tela |

**Regras de agregado** [livro: Vernon]
- [ ] Dentro dele só está o que precisa ser verdade **na mesma transação**.
- [ ] É pequeno. Agregado grande vira disputa de escrita e memória gasta.
- [ ] Refere-se a outros agregados pelo id, sem carregar o objeto.
- [ ] Uma transação muda um agregado. Entre agregados, consistência eventual.
- [ ] "Precisa ser imediato?" Pergunte a quem conhece o negócio: muitas vezes alguns segundos servem.

**Invariantes: quem garante?** Prefira nesta ordem, da garantia mais forte para a mais fraca:
1. O tipo torna o estado inválido impossível de escrever.
2. O banco recusa (chave única, `CHECK`, chave estrangeira).
3. Um único ponto do código confere.
4. Um teste ou monitor avisa depois.

Regra que depende de duas linhas do banco e só é conferida no código tem corrida entre duas
requisições. Leve-a para o banco ou para uma trava.

## 6. Spec que ajuda

```markdown
# Nome, do ponto de vista de quem usa
Status, prioridade, depende de

## Problema        quem sofre, como se percebe, exemplo
## Objetivo        o que passa a ser verdade
## Fora do escopo
## Como fica       o fluxo normal, as bordas, as falhas
## Regras          os invariantes e quem os garante
## Decisões        as escolhas, com o motivo; as abertas, com quem decide
## Fatias          cada uma entregável e testável
## Como conferir   passos que uma pessoa consegue seguir
```

- [ ] Palpites marcados como palpite, para alguém poder corrigir.
- [ ] Curta o bastante para ser lida inteira. Detalhe que o código mostra não entra.
- [ ] Atualizada quando a realidade contrariou o plano. Spec errada é pior que nenhuma.
