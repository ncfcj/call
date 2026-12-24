# Fundamentos: para que serve um teste

## O que um teste compra

Um teste é uma pergunta sobre o comportamento, com resposta automática. Ele paga o próprio custo de três formas:

1. **Avisa que algo quebrou**, enquanto quem mudou ainda lembra do que fez.
2. **Permite mudar o código sem medo.** Sem isso, ninguém refatora, e o código só piora.
3. **Documenta o que o sistema promete**, com exemplos que não ficam velhos em silêncio.

O teste também custa: escrever, esperar rodar, ler quando falha e consertar quando o código muda de forma. Teste que custa mais do que avisa deve ser apagado ou reescrito.

Limites que valem sempre (os sete princípios do ISTQB [oficial]):

- Teste mostra que há defeito. Nunca prova que não há.
- Testar tudo é impossível. Escolha pelo risco.
- Quanto mais cedo o defeito aparece, mais barato ele é.
- Defeitos se agrupam: onde apareceu um, procure outros.
- Teste repetido se desgasta: para achar defeito novo, mude os dados e as perguntas.
- O contexto manda: um jogo e um marca-passo não se testam igual.
- Sistema sem defeito conhecido pode ser o sistema errado. Confira também se resolve o problema da pessoa.

## As quatro qualidades

Vladimir Khorikov avalia um teste por quatro qualidades. [livro]

| Qualidade | Pergunta |
|---|---|
| Protege contra regressão | Se eu quebrar isto, ele falha? |
| Resiste à refatoração | Se eu mudar só a estrutura, ele continua verde? |
| Responde rápido | Eu rodaria a cada mudança? |
| É fácil de manter | Entendo em um minuto o que ele quer? |

Elas se **multiplicam**: zero em uma zera o valor do teste. As três primeiras brigam entre si. O teste de ponta a ponta protege muito e demora. O teste cheio de dublês é rápido e quebra a cada refatoração. **Não ceda na resistência à refatoração**: escolha entre proteção e velocidade. Alarme falso ensina a equipe a ignorar o vermelho.

Kent Beck dá uma lista mais longa, de doze propriedades. [artigo] As que mais decidem no dia a dia: o resultado não depende da ordem (*isolated*), muda quando o comportamento muda (*behavioral*), não muda quando só a estrutura muda (*structure-insensitive*), é sempre o mesmo se nada mudou (*deterministic*) e, quando falha, a causa é óbvia (*specific*).

**Pergunta de bolso**, de Alex Kladov (matklad): se eu trocasse o programa inteiro por uma caixa-preta que faz o mesmo, estes testes ainda serviriam? Se não, eles testam o código, e não o que o programa faz. [artigo]

## Tamanho e alcance são coisas diferentes

"Unitário" e "integração" querem dizer coisas diferentes para cada pessoa. O Google separa dois eixos. [livro]

**Tamanho** é o que o teste pode usar:

| Tamanho | Pode | Não pode |
|---|---|---|
| Pequeno | Um processo | Rede, disco, dormir, outro programa |
| Médio | Vários processos, `localhost`, banco local | Outra máquina |
| Grande | Várias máquinas, ambiente completo | |

**Alcance** é quanto código o teste verifica: uma função, a conversa entre partes, o sistema inteiro.

O tamanho prevê a dor. Numa semana medida pelo Google, falharam às vezes 0,5% dos testes pequenos, 1,6% dos médios e 14% dos grandes. [relato] Então, **para o mesmo alcance, escolha o menor tamanho**. Um teste que passa pela rota HTTP inteira sem abrir socket tem alcance grande e tamanho pequeno.

## Quantos de cada

A pirâmide sugere muitos testes pequenos, alguns de integração e poucos de ponta a ponta. A referência do Google é perto de 80/15/5, e o próprio livro diz que é um ponto de partida. [livro] Duas formas doentes:

- **Casquinha de sorvete:** quase tudo de ponta a ponta. Lento, instável, e não diz onde quebrou.
- **Ampulheta:** muito unitário, muita ponta a ponta e nada no meio. Os defeitos de encaixe só aparecem no fim.

Martin Fowler considera a discussão da proporção uma distração. Importa mais que cada teste tenha limite claro, seja rápido e confiável, e só falhe por motivo útil. [artigo] Na prática:

- **Muita decisão e pouca conversa** (regra, cálculo, estado): testes pequenos, muitos.
- **Pouca decisão e muita conversa** (rota que valida, grava e responde): integração com o banco de verdade.
- **As duas coisas juntas:** separe primeiro. A decisão vai para uma função pura, e o resto fica fino.
- **Nenhuma das duas** (só repassa um campo): não precisa de teste próprio.
- **O caminho que não pode quebrar** (entrar, mandar mensagem, ouvir a voz): um teste de ponta a ponta de cada.

Quando um teste grande falha e nenhum pequeno falhou, escreva o pequeno que faltava. [artigo]

## O que testar primeiro

Regra do Google, com o nome de "regra da Beyoncé": se você não quer que quebre, ponha um teste. [livro] Com tempo curto, nesta ordem:

1. **O que dói mais:** perder dados, vazar dados, deixar entrar quem não pode, cobrar errado, derrubar a chamada.
2. **O tratamento de erro.** Em 198 falhas reais de cinco sistemas distribuídos, 92% das catastróficas vieram de tratar mal um erro que o próprio programa já tinha avisado. Um teste de unidade reproduz 77% das falhas estudadas. [artigo]
3. **O que já quebrou.** Todo defeito corrigido ganha um teste que falhava antes da correção.
4. **O que muda muito.**
5. **As bordas:** vazio, um, máximo, máximo mais um. Veja [casos.md](casos.md).

Não gaste teste com: código gerado, o que o compilador já garante, a biblioteca dos outros, texto que muda por gosto.

## Cobertura: detector, não meta

Cobertura diz quais linhas **rodaram**, não quais foram **conferidas**. Nós medimos isso: um teste chama quatro funções pequenas e quase não confere os resultados. A cobertura dá 100%, e 14 das 20 mutações sobrevivem. [medido, em [mutacao.md](mutacao.md)]

- Num estudo com 31 mil suítes, a relação entre cobertura e capacidade de achar defeito fica de baixa a moderada quando se descontam suítes maiores. Os autores recomendam não usar cobertura como meta de qualidade. [artigo]
- Use para achar o que **ninguém** testa. Linha descoberta é informação. Linha coberta quase não é.
- O Google chama 60% de aceitável, 75% de bom e 90% de exemplar. Diz que ir de 30% a 70% vale muito mais do que de 90% a 95%, e recusa meta única para todos. [relato]
- Meta vira teto: a equipe para quando chega nela. Se for barrar por número, barre a **queda** ou o código novo.

## Testar antes ou depois

TDD é o ciclo: um teste que falha, o código mínimo que o faz passar, arrumar, repetir.

- Em quatro equipes da Microsoft e da IBM, a densidade de defeitos caiu entre 40% e 90%, com 15% a 35% mais tempo de desenvolvimento no começo, segundo a estimativa das próprias equipes. [artigo]
- Num estudo com 39 profissionais, o ganho veio dos **passos pequenos e regulares**. A ordem, teste antes ou depois, não teve influência importante. [artigo]

Recomendação desta skill: trabalhe em passos pequenos, com o teste junto, no mesmo PR. O teste **antes** é obrigatório ao corrigir defeito, porque só assim se sabe que ele pega o defeito.

**Veja o teste falhar pelo menos uma vez.** Se ele nasceu verde, quebre o código de propósito e confira. Teste que nunca falhou não provou nada.

## Quando quem escreve é um agente

Modelos de linguagem erram de um jeito próprio: tendem a afirmar o que o código **faz**, e não o que ele **deveria** fazer. [artigo] Em outro estudo, com 287 programas de alunos com defeito, duas ferramentas que descartam teste que falha entregaram suítes em que 60% e 68% dos testes aprovavam o defeito. [artigo]

Então, ao escrever teste:

1. Tire o resultado esperado do pedido, da spec, do `GLOSSARY.md` ou de uma conta feita à parte. **Nunca copie a saída do programa** para dentro do `assert!`.
2. Se o teste novo falha, pergunte primeiro se o código está errado. Só mude o teste quando puder dizer qual regra ele entendeu mal.
3. Não apague, não enfraqueça, não marque `#[ignore]` e não aumente a tolerância de um teste para o CI ficar verde. Se a regra mudou de verdade, diga isso no PR.
4. Não escreva código que reconhece o teste (valor fixo que só serve ao caso testado).
5. Não encha de testes repetidos. Dez testes da mesma partição valem um.
6. Diga no fim o que ficou **sem** teste, e por quê.

## Código que já existe e não tem teste

1. Ache uma **costura**: um lugar em que dá para trocar o comportamento sem editar ali. Em Rust, costuma ser um parâmetro, um `trait` ou uma função que recebe os dados prontos. [livro, Feathers]
2. Escreva **testes de caracterização**: registram o que o código faz hoje, certo ou errado. É a única hora em que copiar a saída vale, e o nome do teste deve dizer isso.
3. Mude a estrutura com esses testes verdes.
4. Só depois mude o comportamento, com testes do que ele deveria fazer.

Não misture 3 e 4 no mesmo commit.

## Fontes

- Syllabus do ISTQB, v4.0.1: https://www.istqb.org/wp-content/uploads/2024/11/ISTQB_CTFL_Syllabus_v4.0.1.pdf
- *Software Engineering at Google*, capítulo 11: https://abseil.io/resources/swe-book/html/ch11.html
- Instabilidade por tamanho, Google: https://testing.googleblog.com/2017/04/where-do-our-flaky-tests-come-from.html
- Propriedades de um bom teste, Kent Beck: https://medium.com/@kentbeck_7670/test-desiderata-94150638a4b3
- *How to Test*, matklad: https://matklad.github.io/2021/05/31/how-to-test.html
- Formas de suíte, Martin Fowler: https://martinfowler.com/articles/2021-test-shapes.html
- Pirâmide na prática: https://martinfowler.com/articles/practical-test-pyramid.html
- Falhas catastróficas, OSDI 2014: https://www.eecg.utoronto.ca/~stumm/Papers/Yuan-OSDI-14.pdf
- Cobertura e eficácia, ICSE 2014: https://cs.ubc.ca/~rtholmes/papers/icse_2014_inozemtseva.pdf
- Cobertura no Google: https://testing.googleblog.com/2020/08/code-coverage-best-practices.html
- TDD na Microsoft e na IBM: https://doi.org/10.1007/s10664-008-9062-z
- TDD, ordem ou ritmo: https://arxiv.org/pdf/1611.05994
- Modelos afirmam o comportamento atual: https://arxiv.org/html/2410.21136v1
- Geradores que aprovam defeito: https://arxiv.org/html/2412.14137v1
- Costuras: https://martinfowler.com/bliki/LegacySeam.html
- Livros: [bibliografia.md](bibliografia.md)
