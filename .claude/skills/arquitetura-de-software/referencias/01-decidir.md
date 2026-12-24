# 1. Decidir: requisitos, trocas e registro

Sumário: [o que é arquitetura](#o-que-é-arquitetura) · [atributos](#atributos-de-qualidade) ·
[cenários](#cenário-de-qualidade) · [comparar opções](#comparar-opções) · [risco](#risco) ·
[ADR](#adr) · [diagramas](#diagramas-c4) · [vigiar](#funções-de-aptidão) · [organização](#lei-de-conway)

## O que é arquitetura

O conjunto de decisões que são **caras de mudar depois**: em que partes o sistema se divide, quem é
dono de cada dado, como as partes conversam e o que acontece quando uma falha. [julgamento, na linha
de Richards e Ford e de Bass et al.]

Duas ideias organizam o resto [livro: Fundamentals of Software Architecture, 2ª ed.]:

- Tudo em arquitetura é troca. Se você acha que achou algo sem troca, ainda não a identificou.
- **Por que** importa mais do que **como**. O código mostra o como; só o registro guarda o porquê.

## Atributos de qualidade

Funcionalidade diz o que o sistema faz. A arquitetura é escolhida pelos **atributos**: dois sistemas
com as mesmas telas pedem desenhos diferentes se um tem de responder em 50 ms e o outro não.

A ISO/IEC 25010:2023 lista nove características [norma]: adequação funcional, eficiência de
desempenho, compatibilidade, capacidade de interação, confiabilidade, segurança (*security*),
manutenibilidade, flexibilidade (onde ficou a escalabilidade) e proteção contra danos (*safety*). Use
como lista de conferência, não como formulário. Custo e prazo não estão nela e quase sempre decidem.

**Escolha três.** Atributos competem, e um sistema que tenta maximizar todos vira o mais caro e o mais
complexo. [julgamento] Conflitos comuns:

| Ganhar | Costuma custar |
|---|---|
| Disponibilidade (mais cópias) | Consistência ou latência de escrita; dinheiro |
| Latência (cache, cópia perto) | Dado velho; invalidação |
| Escalabilidade (dividir) | Simplicidade, transação, depuração |
| Segurança (mais barreiras) | Latência, usabilidade |
| Flexibilidade (camadas, plugins) | Desempenho e clareza |

## Cenário de qualidade

"Tem de ser rápido" não se testa. O SEI usa cenários com seis partes [livro: Bass, Clements e Kazman]:

| Parte | Exemplo |
|---|---|
| Fonte | 200 pessoas |
| Estímulo | reconectam ao mesmo tempo |
| Ambiente | logo após reiniciar o servidor |
| Artefato | o WebSocket do chat |
| Resposta | todas voltam a receber mensagens, sem perder nenhuma |
| **Medida** | em até 10 s, com p99 de `POST /messages` abaixo de 300 ms |

Sem a medida, não é requisito. Para cada atributo escolhido, escreva um cenário normal, um de
crescimento e um de falha.

## Comparar opções

1. Liste os cenários que decidem, por importância para o negócio e dificuldade técnica (a "árvore de
   utilidade" do ATAM). Fique com os que são altos nos dois.
2. Inclua sempre: **não fazer nada**, **ajustar o que existe** e **máquina maior**.
3. Para cada opção e cenário, escreva o efeito em uma frase com número. Evite notas de 1 a 5 somadas:
   elas escondem que um critério pode ser eliminatório.
4. Marque os **pontos de sensibilidade** (um parâmetro que muda muito um atributo) e os **pontos de
   troca** (um parâmetro que mexe em dois atributos em sentidos opostos). É neles que se mede antes.
   [livro: Clements, Kazman e Klein; visão geral do método no SEI]
5. Pergunte o custo da volta. Decisão reversível se toma rápido e se corrige; decisão irreversível
   merece protótipo.

**Quanto analisar?** Proporcional ao custo de errar. Biblioteca atrás de uma interface: minutos.
Chave de partição, protocolo público ou modelo de dados: dias, com protótipo e medição.

### Construir, adotar ou comprar

| Pergunta | Aponta para |
|---|---|
| Isto diferencia o produto? | Construir |
| O que existe tem um limite que já nos barrou, com prova? | Construir ou trocar |
| É commodity (e-mail, TLS, banco, monitor)? | Adotar |
| Quem conserta às 3 da manhã? | O que a equipe consegue operar |
| Dá para sair em quanto tempo? | Isole atrás de uma interface nossa |

O custo de construir é a manutenção, não a primeira versão.

## Risco

Para cada peça: **probabilidade × estrago**, de 1 a 3 cada. De 6 a 9, trate antes de seguir. Tecnologia
que ninguém da equipe operou começa em probabilidade 3. [livro: Fundamentals, matriz de risco]

Faça também um **pré-morte**: "é daqui a um ano e isto fracassou; o que aconteceu?". Pega o que a
matriz não pega.

## ADR

Registre a decisão que é cara de desfazer, que surpreende quem lê o código, ou que já foi discutida
duas vezes. Uma ou duas páginas, no repositório, numeradas. [relato: Nygard, 2011; Fowler]

- **Contexto:** as forças em jogo, inclusive as que se contradizem, sem defender nada.
- **Decisão:** o que vamos fazer, em voz ativa.
- **Alternativas descartadas:** as sérias, com o motivo.
- **Consequências:** as boas, as ruins e as neutras.
- **Rever quando:** o gatilho, de preferência um número que alguém já vigia.
- **Confiança:** quanto a decisão depende de palpite.

ADR aceito não se reescreve: um novo o substitui e os dois se apontam. No Call, eles ficam em
`docs/adr/` e em português; o formato está nos que já existem.

## Diagramas C4

Quatro níveis de zoom [norma: c4model.com]: **contexto** (o sistema e quem o usa), **contêiner**
(aplicações e bancos que rodam; não é o contêiner do Docker), **componente** (partes de um contêiner)
e **código**. Contexto e contêiner valem quase sempre; componente, às vezes; código, quase nunca.

Todo diagrama precisa de: título com o tipo, legenda, tecnologia em cada caixa e um **verbo e o
protocolo** em cada seta ("envia avisos, HTTP assinado"). Seta sem texto esconde a decisão.

Acompanhe com um diagrama de sequência do caminho principal **e do caminho de falha**.

## Funções de aptidão

Uma regra de arquitetura que ninguém verifica apodrece. Função de aptidão (*fitness function*) é o
teste automático de uma propriedade da arquitetura. [livro: Building Evolutionary Architectures]

| Propriedade | Verificação |
|---|---|
| Só um crate conhece a biblioteca externa | Teste sobre `cargo metadata`, ou `cargo-deny` |
| Rota crítica dentro do prazo | Teste de carga com limite de p99 |
| Migração compatível com a versão anterior | CI roda a versão antiga contra o esquema novo |
| O backup restaura | Restauração agendada que compara contagens |
| O sistema aguenta perder uma peça | Derrubar a peça num ensaio marcado |

## Lei de Conway

O desenho do sistema copia o desenho da comunicação de quem o faz. [relato: Conway, por Fowler]
Consequência: dividir em serviços sem dividir a responsabilidade cria atrito, não autonomia. Com uma
pessoa e vários agentes, a fronteira útil é a que permite **mudar e testar uma parte sem carregar o
resto na cabeça**: módulos com contrato claro, não processos separados. [julgamento]

## Lista de conferência

- [ ] Os três atributos que decidem estão escritos, com medida
- [ ] "Não fazer" e "máquina maior" foram avaliados
- [ ] Cada opção tem o que se perde, não só o que se ganha
- [ ] O caminho de falha está desenhado
- [ ] Sei o custo de voltar atrás
- [ ] Há um gatilho para rever, e alguém ou algo o vigia
- [ ] O ADR existe, se a decisão é cara de desfazer
