# Contador de tempo da chamada

Status: ready-for-human
Prioridade: média (44; importante, não urgente)

Pedido do Nilton em 22/12/2026: ver há quanto tempo a chamada ativa está em andamento, na chamada
privada e nos canais de voz dos servidores.

## O que mostra

- **O tempo é o da chamada, igual para todos**, e não o de cada pessoa. No canal de voz, conta do
  primeiro que entrou ao último que saiu; na privada, desde que atenderam. [palpite]
- **Onde aparece:** no título da faixa da chamada, no painel "Voz conectada" e, nos canais de voz,
  ao lado do nome do canal na lista, também para quem está fora.
- **Formato:** `00:42`, `12:05` e, a partir de uma hora, `1:02:05`.
- Uma queda curta não zera: o canal vazio por menos de 20 s continua a mesma chamada, como na
  privada, e quem está reconectando mantém o seu contador.

## Limites

- Precisa do servidor novo: com um antigo, os canais ficam sem contador (a privada funciona).
- Se o servidor reinicia no meio de uma chamada, quem já estava nela mantém o tempo, mas quem chega
  depois vê a contagem a partir do reinício.

## Como conferir

1. Entre num canal de voz: o contador começa em `00:00` no painel, na faixa e na lista.
2. Com outra conta fora da chamada, o mesmo tempo aparece ao lado do canal; ao entrar, ele continua.
3. Todos saem: o contador some. Depois de 20 s, uma chamada nova começa do zero.
4. Ligue para um amigo: nada enquanto chama; ao atender, os dois contam a partir de `00:00`.
