---
name: arquitetura-de-software
description: "Fundamentos de arquitetura de sistemas para decidir e planejar escala: atributos de qualidade, estilos (monólito, serviços, eventos), capacidade e filas, CAP e consistência, réplica e sharding, cache, resiliência, SLO, tempo real, SFU, migração sem parada e ADR. Use sempre que a conversa tratar de dividir ou juntar serviços, aguentar mais usuários, pôr uma segunda instância, trocar ou replicar o banco, adotar fila, cache, Redis, NATS ou Kafka, alta disponibilidade, recuperação de desastre, custo de nuvem, ou perguntar o que quebra primeiro no Call e no Nexus, mesmo que ninguém diga a palavra arquitetura."
---

# Arquitetura de software

Pesquisa de 23/12/2026. Esta skill serve para **decidir**, não para recitar padrões. Quem a usa
deve sair com uma recomendação, a conta que a sustenta e o sinal que faria mudar de ideia.

Cada afirmação dos capítulos traz a origem:

| Marca | O que é | Quanto confiar |
|---|---|---|
| **[norma]** | Norma ou documentação oficial | Vale para a versão citada |
| **[estudo]** | Artigo com prova ou medição | Vale para o cenário medido |
| **[relato]** | Empresa contando o próprio caso | Aconteceu lá; a escala raramente é a nossa |
| **[livro]** | Obra de referência | Princípio, não número |
| **[código]** | Lido no Call em 23/12/2026 | Confira de novo antes de usar |
| **[conta]** | Calculado aqui | Refaça com os seus números |
| **[julgamento]** | Opinião de quem escreveu | Discuta |

## As sete regras

1. **Toda decisão é uma troca.** Se uma opção parece só ter vantagem, falta achar o custo.
2. **Sem número, não há problema de escala.** "Muitos usuários" vira conexões, pedidos por segundo,
   Mbps e GB, ou não dá para projetar.
3. **Escale o gargalo, não o sistema.** Aliviar o que não limita só gasta dinheiro.
4. **A opção mais simples que cumpre o requisito vence.** Cada peça nova quebra, é atualizada e
   acorda alguém. Uma máquina maior quase sempre é mais simples que duas.
5. **Decida cedo o que é caro de desfazer; adie o resto.** Caro de desfazer: contrato público, chave
   de partição, modelo de dados, dono de cada dado. Barato: biblioteca atrás de uma interface.
6. **Toda chamada pela rede falha de três jeitos:** não chegou; chegou e deu erro; foi feito, mas a
   resposta se perdeu. O terceiro é o que quebra sistemas.
7. **Projete a falha antes do caminho feliz.** O que acontece quando esta peça para? Quem percebe?
   Como volta?

## Como responder

**Pergunta de conceito:** explique em poucas frases, dê um exemplo do Call se houver, e cite a fonte.

**Decisão ou plano:** siga os passos.

1. **Requisito.** Qual atributo está em jogo (latência, disponibilidade, custo, segurança, prazo)?
   Escreva como cenário mensurável ([cap. 1](referencias/01-decidir.md)). Se faltar um número que
   muda a resposta, estime, diga que é estimativa e mostre a partir de que valor a resposta vira.
2. **Estado atual.** Leia o código, os ADRs (`docs/adr/`) e as specs (`.scratch/`). No Call, comece
   pelo [cap. 8](referencias/08-escalar-o-call.md), mas confirme no código: ele envelhece.
3. **Conta.** Carga, capacidade e folga ([cap. 2](referencias/02-capacidade.md)). Ache o primeiro
   recurso a acabar.
4. **Opções.** De duas a quatro, sempre com "não fazer nada" e "máquina maior ou ajuste" na mesa.
5. **Falhas.** Para a opção preferida: o que quebra, o que se perde, como se volta.
6. **Recomendação** com o gatilho que a reabre. Se for cara de desfazer, escreva um ADR.

Formato da resposta a uma decisão:

```markdown
**Recomendo:** <uma frase>
**Por quê:** <o requisito e a conta que decidem>
**O que se paga:** <custos e riscos, sem esconder>
**Descartadas:** <opção: o motivo em uma linha>
**Muda se:** <sinal mensurável que reabre a decisão>
**Próximo passo:** <o menor passo, de preferência uma medição ou algo reversível>
**Certeza:** <alta, média ou baixa, e o que falta saber>
```

Para um plano com vários passos, use o modelo do [cap. 9](referencias/09-evoluir.md#modelo-de-plano).

Separe sempre o que foi medido, o que foi lido e o que é palpite. Se a pergunta depende de versão,
preço ou limite de produto, busque na internet: esta skill tem data.

## Qual capítulo ler

Leia só o que a pergunta pede.

| Pergunta | Capítulo |
|---|---|
| Como comparar opções, escrever ADR, desenhar C4, avaliar risco | [1. Decidir](referencias/01-decidir.md) |
| Quantos usuários aguenta? Onde está o gargalo? Como testar carga? | [2. Capacidade](referencias/02-capacidade.md) |
| Monólito, módulos, serviços, eventos, serverless: qual? | [3. Estilos](referencias/03-estilos.md) |
| Consistência, CAP, consenso, trava distribuída, idempotência, ordem | [4. Sistemas distribuídos](referencias/04-distribuidos.md) |
| Postgres no limite, réplica, partição, sharding, cache, fila, outbox | [5. Dados](referencias/05-dados.md) |
| Timeout, retry, sobrecarga, saúde, SLO, desastre, segurança | [6. Resiliência](referencias/06-resiliencia.md) |
| WebSocket, presença, fan-out, pub/sub, SFU, mídia em várias regiões | [7. Tempo real](referencias/07-tempo-real.md) |
| O que quebra primeiro no Call, e em que ordem escalar | [8. Escalar o Call](referencias/08-escalar-o-call.md) |
| Trocar uma peça ou um banco sem parar; nuvem ou servidor próprio | [9. Evoluir](referencias/09-evoluir.md) |
| Como Discord, Slack, Notion e outros fizeram, e o que aprender | [10. Casos](referencias/10-casos.md) |
| De onde vem isso; o que estudar | [11. Fontes](referencias/11-fontes.md) |

## Diagnóstico rápido

| Sintoma | Primeira suspeita | Olhe antes de mudar |
|---|---|---|
| Latência sobe muito com pouca carga a mais | Um recurso passou de ~80% de uso | Uso e fila de CPU, disco, pool e rede |
| Mais máquinas e a vazão não sobe | Ponto serial: trava, linha quente, um só escritor | Curva de vazão por instância (USL, cap. 2) |
| Mais máquinas e a vazão **cai** | Custo de coordenação entre elas | Tráfego entre nós, contenção, pool somado no banco |
| Média boa, usuário reclama | Cauda: um pedido depende de muitas partes | p95 e p99, por rota |
| Banco lento, CPU do app ociosa | Pool vazio ou consulta sem índice | Espera por conexão, `pg_stat_statements`, travas |
| Caiu, a causa passou e não volta sozinho | Falha metaestável: retry ou cache vazio sustentam | Tentativas por pedido original; corte a carga |
| Tudo cai junto por causa de uma peça | Dependência obrigatória ou health check profundo | O que o `/health` consulta; timeout de cada chamada |
| Dado aparece em um lugar e não em outro | Escrita dupla sem outbox, ou réplica atrasada | Ordem entre gravar e publicar |
| Funciona com uma instância, falha com duas | Estado em memória ou sessão presa a um nó | Mapas globais do processo |

## Antipadrões que mais custam

- **Monólito distribuído:** serviços que só funcionam e só sobem juntos. Paga os dois preços.
- **Banco compartilhado** entre serviços: o esquema vira contrato público sem dono.
- **Microsserviço por moda**, sem equipe independente nem necessidade de escala diferente.
- **Cache para esconder consulta ruim.** Conserte a consulta; o cache traz invalidação e partida fria.
- **Retry em todas as camadas:** multiplica a carga justamente quando ela é o problema.
- **Fila sem limite:** troca um erro rápido por uma espera sem fim.
- **"Exatamente uma vez" pela rede:** projete para pelo menos uma vez, com quem consome idempotente.
- **Alta disponibilidade sem testar a queda:** réplica que nunca assumiu é esperança, não plano.
- **Projetar para 100 vezes** a carga de hoje. Para cerca de 10 vezes, com o caminho para 100 anotado.

## Limites desta skill

Aqui é a arquitetura **do sistema**. Para o resto, use a skill própria, se estiver instalada:

- código, domínio (DDD), testes e processo: `engenharia-de-software`;
- pacotes, NAT e roteamento: `fundamentos-de-rede`;
- kernel, systemd e WSL: `fundamentos-linux`;
- CPU, memória e disco: `fundamentos-de-computacao`; Rust: `rust-performatico`;
- congestionamento, FEC e quadros da tela: `udp-tela-em-tempo-real`.
