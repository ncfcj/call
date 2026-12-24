# 01. O caminho do pacote

Conteúdo: as camadas · uma viagem completa · o caminho de volta · de onde vem a latência · comutação de
pacotes · princípios de projeto · erros comuns.

## As camadas

Cada camada usa a de baixo sem saber como ela funciona, e oferece um serviço à de cima.

| Camada (TCP/IP) | OSI | Endereço | Unidade | Pergunta que ela responde | Exemplos |
|---|---|---|---|---|---|
| Aplicação | 5 a 7 | nome, URL | mensagem | O que os dados significam? | HTTP, DNS, WebSocket, RTP |
| Transporte | 4 | porta | segmento (TCP), datagrama (UDP) | Para qual programa? Com que garantia? | TCP, UDP, QUIC (sobre UDP) |
| Internet | 3 | IP | pacote | Por onde chega na outra rede? | IPv4, IPv6, ICMP |
| Enlace | 2 | MAC | quadro | Quem é o próximo vizinho neste trecho? | Ethernet, Wi-Fi, PPPoE |
| Física | 1 | nenhum | bit, símbolo | Como o bit vira sinal? | cobre, fibra, rádio |

- O modelo OSI de 7 camadas serve de vocabulário; a internet foi construída no TCP/IP. O TLS não cabe
  bem em nenhuma: fica entre o transporte e a aplicação. O QUIC junta transporte e criptografia.
- **O que muda e o que fica.** O MAC muda a cada salto. O IP de origem e destino segue igual de ponta a
  ponta, a não ser que haja NAT. A porta também só muda no NAT.
- **Onde cada aparelho olha.** Switch: MAC. Roteador: IP. NAT e firewall comuns: IP e porta. Proxy e
  balanceador de camada 7: o conteúdo.

### Encapsulamento

```
[Ethernet 14][IPv4 20][UDP 8][RTP 12][voz cifrada + autenticação][FCS 4]
```

No fio, cada quadro Ethernet ainda gasta 8 bytes de preâmbulo e 12 de intervalo. São 38 bytes além do
pacote IP. Pacote cheio de 1500 bytes aproveita ~97% do enlace; um de 100 bytes aproveita 72%. [conta]

## Uma viagem completa

O PC de Ana (atrás do roteador dela) abre `https://exemplo.com`, num servidor em outra rede.

1. **Nome.** O navegador pergunta ao DNS o endereço de `exemplo.com`. Pode vir do cache do app, do
   sistema, do roteador ou do resolvedor do provedor (capítulo 08).
2. **Decisão local ou remota.** O sistema compara o IP de destino com a própria máscara. É da mesma rede?
   Entrega direto. Não é? Entrega ao **gateway padrão**, o roteador.
3. **MAC do próximo salto.** Pela tabela ARP (IPv4) ou NDP (IPv6). Se não souber, pergunta à rede local:
   "quem tem 192.168.0.1?". O quadro leva o MAC do **roteador** e o IP do **servidor**.
4. **LAN.** O switch aprende em que porta está cada MAC e manda o quadro só para lá. No Wi-Fi, o aparelho
   espera o ar ficar livre antes de falar (capítulo 02).
5. **Roteador.** Tira o quadro, lê o IP de destino, desconta 1 do TTL, consulta a tabela de rotas. Como a
   casa tem um só IP público, faz **NAT**: troca IP e porta de origem e anota a troca (capítulo 05).
6. **Modem ou ONT.** Converte o sinal: Ethernet de um lado; luz, coaxial ou par de cobre do outro. No
   PON e no cabo, o envio espera a vez dada pela central (capítulo 04).
7. **Provedor.** Agrega milhares de clientes, talvez com um segundo NAT (CGNAT), e escolhe a saída: rede
   própria, ponto de troca de tráfego (IX.br) ou trânsito pago.
8. **Backbone.** Cada roteador procura o **prefixo mais específico** que contém o destino e passa adiante.
   Ninguém conhece o caminho inteiro. Entre redes de donos diferentes, quem ensina as rotas é o BGP
   (capítulo 03).
9. **Rede do servidor.** Firewall, talvez um balanceador, e a placa do servidor. O sistema confere os
   cabeçalhos e acha o socket pela combinação protocolo, IPs e portas (capítulo 12).
10. **Resposta.** Volta para o IP e a porta que o NAT da Ana criou. O roteador desfaz a troca e entrega
    ao PC.

Antes do primeiro byte de resposta HTTPS nova sobre TCP há três idas e voltas: abrir o TCP, fechar a
chave TLS 1.3 e fazer o pedido. Com HTTP/3 são duas. Some o DNS se não estiver em cache.

### E se os dois PCs estão em casas diferentes, sem servidor?

Nenhum dos dois consegue ser chamado: o NAT de cada um só deixa entrar resposta de algo que saiu. As
saídas são abrir porta em um deles, os dois furarem o NAT juntos (*hole punching*), ou passar por um
intermediário. Veja o capítulo 05.

### E se estão na mesma LAN?

O pacote não sai para a internet: ARP, switch e pronto, em geral bem abaixo de 1 ms no cabo. **Mas** só
se um usar o IP **local** do outro. Se usar o IP público, o pacote vai ao roteador, que precisa
devolvê-lo para dentro (*hairpin* ou NAT loopback). Muitos roteadores domésticos não fazem isso.

## A volta não é o espelho da ida

Cada sentido é roteado sozinho. É comum a volta usar outro caminho, com outra latência e outro gargalo
(**assimetria**). Consequências:

- A metade da ida e volta é só uma estimativa da ida.
- O `traceroute` mostra o caminho de ida; o tempo que ele imprime inclui a volta.
- Medir a ida sozinha exige relógios sincronizados nas duas pontas.
- Plano residencial costuma ter download maior que o upload. Quem **serve** de casa depende do upload.

## De onde vem a latência

```
latência = Σ por salto (propagação + transmissão + processamento + fila)
```
[livro: Kurose e Ross; HPBN]

| Parcela | Conta | Depende de | O que reduz |
|---|---|---|---|
| Propagação | distância ÷ 200.000 km/s na fibra | geografia e rota | ficar perto do usuário, rota melhor |
| Transmissão | bits do pacote ÷ taxa do enlace | taxa do enlace | enlace mais rápido, pacote menor |
| Processamento | tempo do aparelho | roteador, firewall, criptografia | quase sempre desprezível em aparelho bom |
| **Fila** | bytes na frente ÷ taxa de saída | carga do momento | não encher: controle de taxa e AQM |

A **fila** é a única que muda de um segundo para o outro. Por isso é ela que causa jitter e travamento.

**Pisos de ida e volta em fibra, em linha reta saindo de São Paulo** [conta]. O real é maior, porque a
fibra não anda em linha reta e há equipamentos no caminho:

| Destino | Distância | Piso |
|---|---|---|
| Rio de Janeiro | 360 km | 4 ms |
| Porto Alegre | 850 km | 9 ms |
| Fortaleza | 2.370 km | 24 ms |
| Manaus | 2.690 km | 27 ms |
| Miami | 6.570 km | 66 ms |
| Frankfurt | 9.830 km | 98 ms |
| Satélite geoestacionário (subir e descer, ida e volta) | 4 × 35.786 km no vácuo | 477 ms |

Se a medição já está perto do piso, não há ajuste que melhore: só aproximar as pontas.

## Por que pacotes, e não circuito

- **Circuito** (telefonia antiga): reserva o caminho. Atraso constante, mas a capacidade parada se perde.
- **Pacote**: todos dividem o enlace, e quem tem dado usa. Aproveita muito mais, porque nem todos falam
  ao mesmo tempo (**multiplexação estatística**). O preço é a fila quando muitos falam juntos.
- Provedor vende mais banda do que tem (*oversubscription*) contando com isso. Às 21h, a conta às vezes não
  fecha.

## Princípios que explicam o desenho da internet

- **Argumento ponta a ponta.** Uma função que depende da aplicação só pode ser feita por completo com a
  ajuda dela, nas pontas. O artigo usa a voz como exemplo: ao vivo, é melhor aceitar o pacote danificado
  ou pôr silêncio do que atrasar tudo para reenviar. Gravada, vale reenviar. [estudo: Saltzer, Reed e
  Clark, 1984]
- **Estado nas pontas** (*fate-sharing*). Quem guarda o estado da conversa são os participantes, então a
  queda de um roteador não derruba a conversa. O NAT quebra isso: se ele reinicia, a conexão morre.
  [estudo: Clark, 1988]
- **Ampulheta.** Muitas tecnologias embaixo, muitas aplicações em cima, um só IP no meio.
- **Ossificação.** Aparelhos no caminho aprendem a esperar certo formato e barram o resto. É por isso que
  protocolo novo vai dentro de UDP e cifrado, como o QUIC.

## Erros comuns

- "Aumentei o plano e o ping não caiu." Banda não encurta distância. Só ajuda se havia fila.
- "O ping está bom, então a rede está boa." Ping com a rede parada não mostra a fila sob carga.
- "O servidor caiu, o ping não responde." Muita rede bloqueia ICMP. Teste a porta do serviço.
- "O upload é igual ao download." Confira: em muita casa, não é.

Fontes: [bibliografia.md](bibliografia.md), itens L1, L2, L5, A1, A2.
