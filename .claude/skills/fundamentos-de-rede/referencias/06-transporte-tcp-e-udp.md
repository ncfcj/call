# 06. Transporte: TCP e UDP

Conteúdo: portas e sockets · UDP · TCP passo a passo · retransmissão · janelas · Nagle e ACK atrasado · fechamento ·
keepalive e queda · bloqueio de cabeça de fila · TCP contra UDP contra QUIC.

## Portas e sockets

- Porta de 16 bits: 0 a 1023 conhecidas, 1024 a 49151 registradas, 49152 a 65535 dinâmicas. O Linux sorteia de 32768 a 60999 por
  padrão. [produto: kernel]
- Uma conexão TCP é a **quíntupla**: protocolo, IP e porta de origem, IP e porta de destino. Um servidor na 443 aceita milhares de
  clientes na mesma porta porque a origem difere.
- O limite de ~28 mil portas dinâmicas vale **por destino**: aparece em proxy que abre muita conexão para o mesmo IP e porta.
- TCP 7892 e UDP 7892 são portas distintas.

## UDP

Cabeçalho de 8 bytes: portas, tamanho, verificação. Só isso. [norma: RFC 768]

**Dá:** separação por porta e limites de mensagem (um envio, um recebimento). **Não dá:** entrega, ordem, ausência de repetição,
controle de fluxo, controle de congestionamento, conexão, criptografia.

O que a aplicação precisa fazer [norma: RFC 8085]:

- controlar o congestionamento;
- não passar do MTU do caminho;
- aguentar perda, repetição e troca de ordem;
- manter o NAT aberto sem exagero;
- não virar amplificador de ataque (capítulo 10).

A RFC recomenda **usar um transporte pronto** sempre que servir. UDP puro só com motivo.

**Detalhes que mordem:**

- `send` com sucesso só diz que o sistema aceitou. Não que saiu, nem que chegou.
- Buffer de recepção cheio: o sistema **descarta em silêncio**. É perda dentro da própria máquina.
- Datagrama maior que o buffer do programa é cortado; o Windows devolve `WSAEMSGSIZE`.
- **Windows:** mandar para porta fechada pode fazer o *próximo* `recvfrom` falhar com `WSAECONNRESET` (10054). Num servidor com um só
  socket, um cliente que saiu não pode derrubar o laço: ignore esse erro ou desligue com `SIO_UDP_CONNRESET`. [produto: Microsoft]
- Socket UDP "conectado" (`connect`) não manda nada na rede: fixa o destino, filtra a origem e recebe os erros ICMP.

## TCP

Um fluxo de bytes confiável e em ordem. A norma atual é a **RFC 9293** (2022), que reuniu a 793 e as emendas.

**É fluxo, não mensagem.** Dois `send` podem chegar num `recv`, e um `send` em três. Quem quer mensagem põe tamanho na frente
ou usa protocolo que já faz isso (WebSocket, HTTP/2).

### Abertura

```
cliente → SYN
cliente ← SYN+ACK
cliente → ACK (+ dados)
```

- Custa 1 ida e volta. O TLS 1.3 custa mais 1.
- Combina no SYN: MSS, escala de janela, SACK, carimbo de tempo. Sem MSS, supõe 536 bytes no IPv4 e 1220 no IPv6.
- **Recusado na hora** (RST): a máquina existe, a porta está fechada. **Tempo esgotado**: algo descarta em silêncio, firewall ou rota.
  A diferença poupa horas.
- A fila de conexões prontas tem limite: o menor entre o `backlog` do `listen` e `somaxconn` (4096 no Linux desde o 5.4). Estourou:
  conexões novas demoram ou falham com o servidor "vivo".
- *SYN cookies* mantêm o servidor de pé sob inundação de SYN.

### Confirmação e retransmissão

Cada byte tem número. O ACK diz "recebi tudo até aqui"; o SACK diz também "e estes trechos depois do buraco".

| Mecanismo | Quando reenvia | Custo |
|---|---|---|
| **Retransmissão rápida** | 3 ACKs repetidos [RFC 5681] | ~1 RTT |
| **RACK** | um pacote mandado *depois* já chegou, e passou a folga de reordenação [RFC 8985] | ~1 RTT |
| **TLP** | sonda no fim do envio, em ~2 RTT, para não esperar o RTO [RFC 8985] | ~2 RTT |
| **RTO** | silêncio | ≥ 1 s pela norma; 200 ms de mínimo no Linux; dobra a cada falha |

- `RTO = SRTT + 4 × RTTVAR`, com início em 1 s. [norma: RFC 6298] O `srtt` é a média suavizada (peso de 1/8 para a amostra nova).
- **O caso ruim é a perda do último pacote** de uma mensagem curta: não vem nada depois para denunciar. Pedido pequeno sofre mais com
  RTO do que arquivo grande.

### Duas janelas

- **Janela do receptor** (`rwnd`): quanto espaço o outro tem. É controle de **fluxo**: protege o destino.
- **Janela de congestionamento** (`cwnd`): quanto a rede parece aguentar. Protege a **rede**. Veja o capítulo 07.

Em trânsito cabe o **menor** dos dois. Vazão máxima ≈ janela ÷ RTT. Sem escala de janela, 64 KiB com 100 ms dá 5,2 Mbps, seja
qual for o plano. [conta] A escala leva a até 1 GiB. [norma: RFC 7323]

**Janela zero:** o programa do outro lado parou de ler. O problema não é a rede. Aparece no Wireshark como *TCP ZeroWindow*.

### Nagle e ACK atrasado

- **Nagle** junta escritas pequenas enquanto há dado sem confirmação. **ACK atrasado** segura a confirmação para ir junto da resposta
  (até 500 ms pela norma; ~40 ms no Linux em geral).
- Os dois juntos, com "escreve, escreve, lê", criam uma espera de ~40 ms ou mais por mensagem.
- **Interativo:** `TCP_NODELAY` ligado **e** junte a mensagem inteira num só `write`. Sem isso, cada pedacinho vira um pacote.

### Fechamento

- `FIN` de cada lado. Pode fechar só o envio e continuar lendo.
- **TIME_WAIT:** quem fecha primeiro espera, para que pacote velho não caia em conexão nova. A norma diz 2 × MSL, com MSL de 2 min;
  o Linux usa 60 s fixos. É normal ver muitos. Não "conserte" com ajuste obscuro: reaproveite conexões.
- **CLOSE_WAIT acumulando é defeito do seu programa:** o outro fechou, e você não fechou o socket.
- **RST** corta sem despedida e joga fora o que estava no buffer. Vem de porta fechada, programa que morreu, firewall ou NAT que
  esqueceu a conexão.

### O outro sumiu. Como saber?

Sem dados em trânsito, o TCP **nunca** percebe um cabo puxado. Com dados, o Linux insiste por ~15 minutos (`tcp_retries2 = 15`, uns
925 s). O keepalive começa em 2 h, com 9 sondas a cada 75 s. [produto: kernel]

Por isso: **batimento na aplicação**, com prazo de 2 a 3 intervalos. Funciona através de proxy, testa o programa e não só o sistema, e
mantém o NAT.

**Meia conexão:** um lado reiniciou e o outro acha que está ligado. Só aparece no próximo envio, com RST.

## Bloqueio de cabeça de fila

O TCP entrega em ordem. Perdeu o pacote 5? O 6 ao 50 já chegaram e ficam presos até o reenvio, ao menos 1 RTT.

- **HTTP/2** sobre TCP: uma perda trava **todas** as requisições juntas. [norma: RFC 9114]
- **Voz sobre TCP:** cada perda vira um silêncio de pelo menos 1 RTT seguido de áudio velho em rajada.
- **QUIC:** ordem só dentro de cada fluxo; um não trava o outro.

## Comparação

| | TCP | UDP | QUIC |
|---|---|---|---|
| Entrega e ordem | sim, um fluxo | não | sim, por fluxo; datagramas sem garantia são opcionais [RFC 9221] |
| Congestionamento | sim | **é com você** | sim |
| Criptografia | à parte (TLS) | à parte (DTLS, SRTP) | embutida (TLS 1.3) |
| Abrir com criptografia | 2 RTT | depende | 1 RTT; 0 na volta |
| Troca de rede | cai | depende | o **cliente** migra sem cair |
| Passa em rede restrita | quase sempre | 95% a 97% das redes | igual ao UDP |
| CPU | baixa, placa ajuda | média | maior |
| Onde mora | no sistema | no sistema | na aplicação |

**Regra curta:** precisa chegar tudo? TCP ou QUIC. O dado velho perde o valor? UDP com um protocolo de tempo real por cima
(capítulo 09). Escreveu "UDP confiável" à mão? Pare e use QUIC.

Fontes: [bibliografia.md](bibliografia.md), itens L2, L4, N9, N11, N14, N27, P6 a P8.
