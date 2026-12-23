---
name: refatoracao-e-qualidade
description: Usar antes de dar por terminada qualquer tarefa que mudou código, para revisar o próprio diff, e ao refatorar, limpar código ou avaliar a qualidade de um trecho ou PR.
---

# Refatoração e qualidade de código

Pesquisa de 23/12/2026. Este arquivo tem o roteiro da revisão final e as regras do dia a dia. As receitas, os exemplos e as fontes ficam nos capítulos em `referencias/`: abra só o do assunto.

**Terminado** quer dizer: faz o que foi pedido, não quebrou o que existia, há prova disso, e a próxima pessoa entende e muda sem medo. Código que só passa nos testes ainda não chegou lá.

## Qual capítulo abrir

| Você vai... | Leia |
|---|---|
| Revisar o próprio diff numa mudança média, grande ou arriscada | [revisao-final.md](referencias/revisao-final.md) |
| Dar nome a um incômodo no código e achar o remédio | [cheiros.md](referencias/cheiros.md) |
| Aplicar uma refatoração passo a passo | [catalogo.md](referencias/catalogo.md) |
| Refatorar sem teste, em etapas, ou uma parte grande | [processo.md](referencias/processo.md) |
| Decidir nomes, tamanho de função, comentários e abstrações | [clareza.md](referencias/clareza.md) |
| Mover, extrair ou reordenar código **Rust** | [armadilhas-rust.md](referencias/armadilhas-rust.md) |
| Usar lints e métricas, ou escolher que dívida pagar | [metricas.md](referencias/metricas.md) |
| Conferir uma fonte ou saber que livro ler | [fontes.md](referencias/fontes.md) |

Origem das afirmações: **[livro]** e **[artigo]** de autor reconhecido, **[estudo]** pesquisa com dados, **[oficial]** documentação, **[medido]** rodado por nós, **[nosso]** do Call ou do Nexus. O que não tem marca é recomendação desta skill.

## A revisão final

Faça **depois** que a funcionalidade está pronta e os testes passam, e **antes** de dizer que terminou. Se a mudança tem poucas linhas e nenhuma lógica (texto, constante, documentação), bastam os passos 1, 2 e 8.

1. **Veja o diff inteiro, como se fosse de outra pessoa.** Rode `git fetch origin main`, `git status --short` (arquivo novo não aparece no diff) e `git diff $(git merge-base origin/main HEAD)`, que inclui o que ainda não foi commitado. Leia todas as linhas, e a função inteira em volta de cada trecho.
2. **Confronte com o pedido.** Releia a mensagem original. Cada item pedido tem uma mudança? Cada mudança serve a um item? O que sobrou sai do diff.
3. **Procure o erro.** Para cada função mudada: vazio, zero, limite, valor repetido, falha no meio, duas chamadas ao mesmo tempo, versão antiga do outro lado. Diga a entrada concreta que quebra.
4. **Procure o que já existe.** Para cada função, tipo ou constante nova, busque no repositório por outro nome e pelo que ela faz.
5. **Tente apagar.** Parâmetro com um valor só, camada que só repassa, opção que ninguém pediu, tratamento de caso impossível, código que a mudança deixou morto.
6. **Clareie.** Nome que não diz o que é, função que mistura assuntos, `if` dentro de `if`, comentário que repete o código ou ficou velho.
7. **Desconfie dos testes.** Estrague o código de propósito: algum teste cai? Algum teste foi afrouxado para passar?
8. **Rode as ferramentas e guarde a saída.** Formatador, lint, testes do que mudou e, no fim, os portões do repositório.
9. **Relate.** O que mudou, como foi provado, o que não foi testado e o que ficou de fora.

### Cada achado tem um destino

| Achado | O que fazer |
|---|---|
| Errado, ou falta algo pedido | Corrija, com um teste que falhava antes |
| Pior de manter, dentro do que você mudou | Corrija agora, com os testes verdes |
| Problema antigo, fora do pedido | Não mexa. Anote no relato, com arquivo e linha |
| Conserto quebra algo que já funciona ou muda o pedido | Pare e pergunte |
| Gosto pessoal, sem consequência que você saiba dizer | Descarte |

**Quando parar.** Corrigiu algo? Reveja só o que corrigiu e rode de novo os testes atingidos. Se a segunda passada só traz gosto pessoal, acabou. Quem é mandado achar defeito sempre acha: num estudo, pedir explicação e conserto fez o GPT-4o recusar mais código que estava certo. [estudo]

**Outro par de olhos.** Um modelo de linguagem revisa pior o que ele mesmo escreveu na conversa. [estudo] Se a mudança mexe com concorrência, autenticação, protocolo, migração de banco ou passa de umas 400 linhas, peça a revisão a um agente com contexto novo, quando houver essa opção. Entregue o pedido e o diff, sem a sua explicação ([como fazer](referencias/revisao-final.md#revisor-com-contexto-novo)).

## Regras do dia a dia

**Refatorar**
1. Refatorar é mudar a estrutura **sem mudar o comportamento**. Mudou o comportamento, é outra coisa, e vai em outro commit.
2. Só com testes verdes. Sem teste no trecho, escreva antes um que registre o que o código faz hoje.
3. Passos pequenos: compila e passa nos testes a cada um. Deu errado, volte ao último ponto verde em vez de consertar para a frente.
4. Refatore para facilitar a mudança de agora. Não por esporte, nem por um futuro que ninguém pediu.
5. Na mudança de contrato (protocolo, banco, API), siga: põe o novo, migra todos, tira o velho.

**Simplicidade**
6. A ordem é de Kent Beck: passa nos testes, mostra a intenção, não repete **conhecimento**, tem o mínimo de peças. [livro]
7. Duas cópias parecidas podem ficar. Na terceira, ou quando esquecer uma delas vira defeito, junte.
8. Abstração errada sai mais cara que repetição. Se ela ganha um `if` por cliente, desfaça e recomece. [artigo]
9. Extraia uma função quando dá para entender o que ela faz sem ler o corpo. Não há número mágico de linhas.

**Clareza**
10. Se está difícil achar o nome, a coisa provavelmente faz mais de uma coisa.
11. Caso especial sai cedo, no topo. O caminho principal fica sem recuo.
12. Comente o porquê, a unidade, o limite e a surpresa. Mudou o código, releia o comentário ao lado.
13. Siga o estilo do arquivo em volta, mesmo que você prefira outro.

## Vícios de agente para caçar no próprio diff

- Função nova que o repositório já tinha. Num estudo de um projeto Python, os PRs de agentes tiveram 1,87 vez a repetição dos de pessoas. [estudo]
- Teste mudado, ignorado ou escrito em volta do defeito para ficar verde.
- `catch`, valor padrão ou `unwrap_or_default()` que esconde a falha em vez de tratá-la.
- Proteção contra caso que o tipo já torna impossível.
- Interface, configuração ou "gerenciador" com um único uso.
- Comentário que narra a conversa: "agora usa", "como pedido", "corrigido".
- Renomeação e reformatação de passagem, que escondem a mudança de verdade.
- Sobras: log de depuração, arquivo temporário, `TODO` sem dono, dependência que ninguém usa.
- Dizer "testado" sem ter rodado, ou ter rodado antes da última edição.

## No Call e no Nexus

- Os portões estão em `docs/qualidade.md` do Call: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, testes, `cargo deny check` e mutação nas linhas alteradas.
- O app desktop fica **fora** da mutação e quase todo é testado à mão. Ao mexer nele, tire a regra da tela para uma função pura e teste a função.
- Código com `cfg(windows)` parece morto no Linux. Antes de apagar, procure o nome no repositório inteiro.
- App antigo fala com servidor novo. Renomear campo ou variante de `crates/proto` ou do `nexus-proto` quebra quem não atualizou.
- Para Rust em si, use a skill `rust-performatico`. Para o caminho completo da tarefa, a do roteiro de desenvolvimento: esta é a última etapa dele.
