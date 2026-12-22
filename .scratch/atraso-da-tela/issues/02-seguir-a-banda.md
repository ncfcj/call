# Nunca mandar mais do que a rede aguenta

Status: ready-for-human
Prioridade: alta
Depende de: Nexus PR 17 no ar

A etapa 2 da [spec](../spec.md). Foi feita antes de o log da [etapa 1](01-medir-o-atraso.md) confirmar a
causa numa chamada real: o laboratório reproduz o sintoma, mas falta ver o mesmo em casa.

## O que foi feito

- **Nexus:** mede a fila nos dois trechos pela hora em que cada pacote chega, e tira dela quanto cabe. A
  taxa só cai com fila ou com mais de 10% de perda.
- **Quem transmite:** o codificador segue a `Banda` antes de cada quadro, sem passar da taxa escolhida.
  Com a fila cheia, o quadro nem é codificado. O log diz `a taxa segue a rede`.
- **Quem assiste com internet lenta** recebe metade dos quadros; se nem ela cabe, pula de quadro-chave em
  quadro-chave. O host só baixa a taxa se **todos** os que assistem têm internet menor que o vídeo.

## As camadas de tempo

A pergunta que a spec deixou aberta:

| Codificador | Duas camadas |
|---|---|
| OpenH264 | sim, testado |
| Placa de vídeo (Media Foundation) | pedidas; falta conferir em cada placa |

Sem elas, quem não acompanha pula até o próximo quadro-chave.

## Falta

- [ ] Transmitir da placa de vídeo para alguém com internet menor que o vídeo, com outra pessoa
  assistindo, e conferir que só a primeira vê menos quadros.
- [ ] Um download pesado no meio da transmissão: a imagem perde nitidez, e o atraso não acumula.
