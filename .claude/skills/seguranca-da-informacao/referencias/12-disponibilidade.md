# 12. Disponibilidade

Derrubar é mais fácil que invadir. A defesa contra volume é de quem está na frente (proxy, provedor); a defesa contra pedido
**caro** é nossa.

O ataque de rede, a amplificação e o que fazer com o IP de casa estão na `fundamentos-de-rede`, 10.

## O tamanho do que existe

No terceiro trimestre de 2026 a Cloudflare barrou 18,2 milhões de ataques: 98% dos de rede abaixo de 1 Gbps e 96% com menos de
10 minutos. Inundação UDP foi 31%. [estudo: E6]

Leitura: "pequeno" para ela é fatal para uma casa com 500 Mbps. E em 10 minutos ninguém reage à mão: ou a defesa já está ligada, ou o
ataque acaba antes de você abrir o painel.

## Assimetria: a conta que importa

Para cada rota: **quanto custa mandar, quanto custa atender?** Ataque bom é barato para quem manda.

| Operação | Manda | Gasta | Teto |
|---|---|---|---|
| Conferir senha | 100 bytes | 19 MiB e dezenas de ms de CPU | Vagas simultâneas ([04](04-identidade-e-sessao.md)) |
| Abrir imagem | centenas de KB | centenas de MB | Dimensões e vagas |
| Busca com `LIKE '%x%'` | 20 bytes | Tabela inteira | Índice, prazo da consulta |
| Lista sem página | 50 bytes | Tudo | Limite no servidor |
| Mensagem numa sala | 1 pacote | N cópias | Ritmo por pessoa |
| Começar conexão segura | 1 pacote | Conta de chave e memória | Provar endereço; teto de meias conexões |
| JSON aninhado | poucos KB | Pilha | Profundidade (o `serde_json` para em 128) |
| Regex com volta atrás | 30 bytes | Minutos | Crate `regex`, que é linear |

## As cinco coisas que têm teto

1. **Tamanho:** corpo, cabeçalho, mensagem, arquivo, campo, e o tamanho **depois** de descompactar.
2. **Quantidade:** itens, conexões por pessoa e por IP, salas, inscrições.
3. **Tempo:** ler cabeçalho, ler corpo, atender, consultar, ficar parado.
4. **Ritmo:** por IP (IPv6 por /64), por conta, por alvo.
5. **Simultaneidade:** quantas operações caras **ao mesmo tempo**. É a que mais se esquece: o limite por IP não a cobre.

Ao bater no teto, **recuse cedo e barato**: 413, 429 ou 503 com `Retry-After`. Fila comprida só atrasa a queda.

```rust
// axum/tower: tamanho e prazo em tudo; exceção só onde precisa
.layer(DefaultBodyLimit::max(64 * 1024))
.layer(TimeoutLayer::with_status_code(StatusCode::SERVICE_UNAVAILABLE, Duration::from_secs(10)))
```

`SET statement_timeout` no banco, e um conjunto de conexões com prazo de espera.

**A conta do teto de memória:** `vagas × custo + base < limite do contêiner`, com folga. Refaça ao mudar qualquer um dos três.

## Cair com elegância

- Teto de memória por contêiner: um cai sem levar os outros. Reinício com espera crescente.
- O que é essencial primeiro: chamada em curso vale mais que entrada nova, que vale mais que histórico.
- Reconexão com espera **aleatória**. Sem isso, os seus próprios clientes atacam o servidor quando ele volta.
- Dependência fora do ar tem prazo curto e resposta definida.
- Disco cheio derruba o banco: cota para arquivos, rotação de log, alarme em 80%.

## HTTP/2

Os ataques *Rapid Reset* (2023) e *MadeYouReset* (2025) abriam e cancelavam pedidos sem parar: o cliente não paga, o servidor já
começou. [incidente: I12] Mantenha `hyper` e `h2` em dia. No nosso controle: cancelar o pedido **cancela o trabalho**?
`spawn_blocking` não para quando a conexão cai.

## UDP e mídia

- **Não responda mais do que recebeu** a endereço não provado: é o que impede virar amplificador. No QUIC o teto é 3 vezes.
- Pacote desconhecido: descarte sem responder, sem reservar memória e sem uma linha de log por pacote.
- **Corrida do `ClientHello`:** vários servidores de mídia caíam quando um pacote forjado chegava antes do verdadeiro. Correção: só
  aceitar DTLS de endereço que o ICE já validou. [incidente: I10] Teste isso no seu.
- Pedido de quadro-chave é caro para quem transmite: limite por quem pede e por quem recebe.
- Inscrição, camadas e taxa vêm do cliente: valide faixa e quantidade.
- Interpretador de RTP, RTCP, SCTP e SDP: fuzzing.
- Consertar perda reenviando mais, sem teto, vira ataque contra si mesmo.

Sala de chamada **expõe endereços**: por servidor (SFU), os participantes veem só o do servidor; direto entre pessoas, cada um vê o
do outro. Diga isso antes de oferecer conexão direta.

## Testar

- `oha -n 2000 -c 200` na rota mais cara, num ambiente de teste, olhando memória (`docker stats`), e não só o tempo.
- Conexões abertas sem mandar nada: quantas até recusar?
- Arquivo do tamanho máximo, 20 de uma vez.
- Teste de carga em servidor de produção **derruba produção**. E em serviço de terceiro, sem autorização, é ataque.

Fontes: E6, I10, I12, N1, N5, N10.
