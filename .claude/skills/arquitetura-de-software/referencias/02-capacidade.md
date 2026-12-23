# 2. Capacidade: a conta antes do desenho

Sumário: [vocabulário](#vocabulário) · [Little](#lei-de-little) · [filas](#uso-e-espera) ·
[Amdahl e USL](#por-que-mais-máquinas-param-de-ajudar) · [cauda](#a-cauda) · [estimar](#estimar-em-cinco-linhas) ·
[ordens de grandeza](#ordens-de-grandeza) · [achar o gargalo](#achar-o-gargalo) · [testar carga](#teste-de-carga)

## Vocabulário

- **Carga:** o que chega (pedidos/s, conexões, Mbps).
- **Vazão:** o que é concluído. **Vazão útil** (*goodput*): o que é concluído sem erro e a tempo de
  servir a quem pediu. Só ela importa. [relato: AWS]
- **Latência:** o tempo que quem pediu esperou, com a fila. **Tempo de serviço:** só o trabalho.
- **Escalabilidade:** quanto a vazão cresce quando se somam recursos. Não é o mesmo que desempenho:
  um sistema pode escalar bem e ser lento.

## Lei de Little

**L = λ × W**: itens dentro do sistema = chegadas por segundo × tempo médio lá dentro. Vale para
qualquer distribuição e qualquer ordem de atendimento, desde que o que entra saia. [estudo: Little, 1961
e 2011]

- 200 pedidos/s × 0,05 s = **10 pedidos em andamento**.
- Pool de 5 conexões, 4 ms de uso por pedido: teto de 5 / 0,004 = **1.250 pedidos/s**. Se cada pedido
  segura a conexão por 40 ms, o teto cai para 125. **Encurtar o uso da conexão vale mais que
  aumentar o pool.** [conta]
- 1.000 mensagens na fila, 50 processadas por segundo: quem entra agora espera 20 s.

## Uso e espera

Quanto mais ocupado o recurso, mais a fila cresce, e não em linha reta. No modelo mais simples (M/M/1),
tempo de resposta = serviço / (1 − uso):

| Uso | Resposta em relação ao serviço |
|---|---|
| 50% | 2× |
| 80% | 5× |
| 90% | 10× |
| 95% | 20× |

Sistemas reais têm vários servidores e outra distribuição, então use a tabela pela **forma**, não pelo
valor. Duas lições: planeje o pico para 60% a 70% de uso, e desconfie de quem promete 95%. Picos e
variação pioram tudo; por isso trabalho pesado e trabalho rápido não devem dividir a mesma fila.

## Por que mais máquinas param de ajudar

**Amdahl:** se uma fração σ do trabalho é serial, o ganho nunca passa de 1/σ. Com 5% serial, o teto é
20×, com quantas máquinas for.

**Lei Universal da Escalabilidade (USL)** soma o custo de as partes combinarem entre si
[estudo: Gunther, 2008]:

```
C(N) = N / (1 + σ(N − 1) + κN(N − 1))        pico em N* = √((1 − σ) / κ)
```

- **σ, contenção:** espera por algo único (trava, linha quente, um só escritor).
- **κ, coerência:** cada nó conversa com os outros. Cresce com N², e por isso a vazão **cai** depois
  do pico.

Exemplo: σ = 0,05 e κ = 0,001 dão pico em 31 nós, com ganho de só 9×. [conta] Para usar: meça a vazão
com 1, 2, 4 e 8 (threads ou instâncias), ajuste a curva e veja qual termo domina. σ alto pede quebrar a
trava; κ alto pede parar de compartilhar estado, ou seja, particionar.

**Compare com uma thread bem escrita.** McSherry et al. mediram sistemas distribuídos de grafos com
centenas de núcleos perdendo para um laptop com uma thread. [estudo: COST, 2015] Escalar bem uma
implementação ruim não é vitória.

## A cauda

- Se 1% dos pedidos de um serviço é lento e uma tela depende de 100 respostas, **63%** das telas são
  lentas (1 − 0,99¹⁰⁰). [estudo: Dean e Barroso, 2013]
- Meça p50, p95, p99 e o máximo. **Nunca tire média de percentis**: some os histogramas.
- Remédios [mesma fonte]: menos dependências por tela; responder com o que chegou a tempo; pedido
  repetido a outra réplica só depois do p95 (cerca de 5% de carga a mais); trabalho em pedaços pequenos.

## Estimar em cinco linhas

1. **Usuários ao mesmo tempo no pico** (não cadastrados). Sem dado, suponha e diga.
2. **Taxa por usuário** em cada ação que custa.
3. **Multiplicador de saída** (*fan-out*): uma mensagem para 500 pessoas são 500 envios.
4. **Tamanho × taxa** = banda; **tamanho × taxa × retenção** = disco (some ~2× de índices e folga).
5. Divida pela capacidade de uma unidade **medida**, com 30% a 40% de folga, e mais uma para poder
   perder uma.

Exemplo, um chat [conta, com números supostos]: 5.000 conectados, 1 mensagem a cada 60 s por pessoa =
83 mensagens/s gravadas. Cada uma vai para 200 conectados: 16.700 envios/s. A 600 bytes: 80 Mbps de
saída. Em 30 dias, a 25% do pico em média: 54 milhões de linhas, ~65 GB com índices e folga. **O banco sente pouco; a
saída sente muito.** É essa a cara de um chat.

## Ordens de grandeza

Para saber se um plano é absurdo, não para dimensionar. Números clássicos, de ~2012; o hardware atual é
melhor sobretudo em SSD e rede. [relato: lista de Jeff Dean e Peter Norvig, no gist de J. Bonér]

| Operação | Ordem |
|---|---|
| Ler da memória | 100 ns |
| Ler 4 KB de SSD ao acaso | 150 µs (NVMe atual: dezenas de µs) |
| Ida e volta no mesmo datacenter | 0,5 ms |
| Ida e volta Califórnia–Holanda | 150 ms (piso da luz na fibra: ~90 ms; melhora pouco) |

Referências medidas por outros, em cenários favoráveis:

| O quê | Quanto | Origem |
|---|---|---|
| WebSockets parados numa máquina | 2 milhões (40 núcleos, 128 GB, Phoenix) | [relato, 2015] |
| SFU, só áudio, 10 falando e 3.000 ouvindo | 960 mil pacotes/s de saída, voz a ~3 kbps em média (só ~184 Mbps), 80% de 16 núcleos | [norma: LiveKit] |
| SFU, 150 câmeras com 150 pessoas | ~744 Mbps de saída, 85% de 16 núcleos | [norma: LiveKit] |
| Site com ~2 bilhões de pedidos/mês | 9 servidores web a 5–10% de uso | [relato: Stack Overflow, 2022] |

Uma máquina moderna leva muito mais do que se costuma supor. Meça a sua antes de comprar a segunda.

### Disponibilidade

| Alvo | Parada por mês | Por ano |
|---|---|---|
| 99% | 7,3 h | 3,7 dias |
| 99,9% | 44 min | 8,8 h |
| 99,95% | 22 min | 4,4 h |
| 99,99% | 4,4 min | 53 min |

Em série, multiplica: cinco peças de 99,9% dão 99,5%. Em paralelo, duas de 99% dariam 99,99%, **só se
as falhas fossem independentes**. Mesma tomada, mesma internet, mesmo deploy ou mesmo bug: não são.

## Achar o gargalo

Para cada recurso (CPU, memória, disco, rede, e também pool, trava, fila, descritores), olhe **uso,
saturação e erros** (método USE, de Brendan Gregg). Para cada serviço, **taxa, erros e duração** (RED).

1. Há saturação em algum recurso? É ele.
2. Nada saturado e está lento? Alguém espera: trava, pool, chamada externa, thread bloqueada.
3. Mude **uma** coisa e meça de novo. O gargalo anda: consertar um revela o próximo.

## Teste de carga

- **Carga aberta** (chegam X por segundo, haja o que houver), não fechada (N clientes que esperam a
  resposta). A fechada diminui a pressão justo quando o sistema trava, e esconde a cauda (*coordinated
  omission*).
- **Suba até quebrar.** O que se quer saber é onde a vazão útil para de subir e se ela **estaciona ou
  despenca**. Estacionar recusando o excesso é o comportamento certo. [relato: AWS; Google SRE]
- **Teste a rampa e o degrau.** Partida com cache vazio e reconexão em massa são degraus.
- **Teste a volta:** tire a carga e veja se o sistema se recupera sozinho.
- O gerador precisa rodar em outra máquina e ter folga. Repita ao menos três vezes.
- Anote commit, máquina, dados no banco e configuração. Sem isso, o número não compara com nada.
- Não meça capacidade só em pedidos/s: o custo por pedido muda com a versão e com o cliente. Prefira
  CPU, memória e banda por unidade de trabalho. [relato: Google SRE]
