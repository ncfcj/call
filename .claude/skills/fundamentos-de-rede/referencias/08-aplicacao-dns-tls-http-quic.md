# 08. DNS, TLS, HTTP, QUIC e WebSocket

Conteúdo: DNS · TLS · HTTP/1.1, 2 e 3 · QUIC · WebSocket, SSE, long polling · WebTransport e MoQ · proxies e CDN · timeouts e novas
tentativas.

## DNS

Traduz nome em dado: endereço, servidor de e-mail, texto.

**Caminho:** app → cache do sistema → **resolvedor** (provedor, 1.1.1.1, 8.8.8.8) → raiz → `.br` → servidor **autoritativo** do domínio.
O resolvedor guarda a resposta pelo **TTL**.

| Registro | Para |
|---|---|
| A / AAAA | IPv4 / IPv6 |
| CNAME | apelido; não pode ficar na raiz do domínio (há contornos do provedor de DNS) |
| MX, TXT | e-mail; provas de posse, SPF, DKIM |
| NS, SOA | quem manda na zona |
| SRV | serviço com porta |
| **HTTPS / SVCB** | já informa HTTP/3 e chaves de ECH antes de conectar [RFC 9460] |
| CAA | quem pode emitir certificado |

- Usa UDP 53 e cai para TCP 53 quando a resposta não cabe. **Bloquear TCP 53 quebra respostas grandes.**
- **"Propagação" não existe**: são caches vencendo. Antes de uma mudança, baixe o TTL (300 s) com antecedência de um TTL antigo.
- **Resposta negativa também fica em cache.** Criou o nome depois de consultá-lo? Espere.
- DoT (853) e DoH (443) cifram a pergunta até o resolvedor. DNSSEC assina a resposta, sem esconder.
- **DNS dinâmico:** um cliente atualiza o registro quando o IP muda. Conexão aberta não se beneficia, só a próxima.
- **Muito app guarda o IP para sempre.** Ao reconectar, resolva de novo.
- Ferramentas: `Resolve-DnsName` no Windows; `dig +trace nome` no Linux.

## TLS

Garante sigilo, integridade e que o servidor é quem diz ser. A norma atual do TLS 1.3 é a **RFC 9846** (07/2026), que substituiu a 8446 e
a do 1.2. O TLS 1.2 está em congelamento de recursos (RFC 9851), e protocolo novo deve exigir 1.3 (RFC 9852).

- **Abertura em 1 RTT.** O 1.2 gastava 2.
- **0-RTT** na volta: manda dado no primeiro pacote, **mas ele pode ser repetido por um atacante** e não tem sigilo futuro. Só para pedido
  que pode ser refeito sem efeito.
- Só cifras com autenticação, e sigilo futuro sempre.
- **Pós-quântico:** a troca híbrida X25519MLKEM768 virou RFC 10024 (08/2026). O ClientHello cresce e pode ocupar dois pacotes: equipamento
  antigo que supõe um só falha.
- **SNI** mostra o nome do site às claras. O **ECH** (RFC 9849, 03/2026) esconde.
- **Certificado:** nome certo, dentro do prazo, cadeia completa. Falta do intermediário funciona no navegador e falha em outros programas.
- **Relógio errado** no aparelho = certificado inválido.
- **DTLS** é o TLS sobre UDP. No WebRTC, só combina as chaves; a mídia vai em SRTP.
- Nunca desligue a verificação para "resolver" erro. Ache a causa.

## HTTP

| | 1.1 | 2 | 3 |
|---|---|---|---|
| Transporte | TCP | TCP | QUIC (UDP) |
| Pedidos juntos | um por vez por conexão | muitos, numa só | muitos, numa só |
| Uma perda trava | aquela conexão | **todos** | só o fluxo atingido |
| Até o primeiro byte, conexão nova | 3 RTT | 3 RTT | 2 RTT |
| Norma | 9112 | 9113 | 9114 |

- A semântica (métodos, códigos, cache) é a mesma nas três: RFC 9110.
- Como o cliente descobre o 3: cabeçalho `Alt-Svc` ou registro HTTPS no DNS. Se o UDP falhar, volta ao TCP. [norma: RFC 9114]
- **Onde o 3 ajuda:** rede com perda, móvel, muitos pedidos juntos. **Onde não ajuda:** LAN, servidor a servidor, um arquivo grande em rede limpa.
- **Reaproveite conexões.** Cliente HTTP novo a cada pedido paga TCP e TLS toda vez, e gasta portas. Um cliente por programa.
- Conexão guardada que o outro lado já fechou falha no próximo uso: o prazo de ocioso do cliente deve ser **menor** que o do servidor.

## QUIC

Transporte sobre UDP, com TLS 1.3 dentro. [norma: RFC 9000, 9001 e 9002]

- **Fluxos independentes** e, com a RFC 9221, **datagramas sem garantia** na mesma conexão.
- **Identificador de conexão:** sobrevive à troca de IP e porta. Só o **cliente** migra na versão 1.
- Pacote inicial de ao menos 1200 bytes; sem fragmentar.
- Antes de validar o endereço, o servidor manda no máximo **3 vezes** o que recebeu: defesa contra amplificação.
- Perda: 3 pacotes de folga ou 9/8 do RTT. RTT inicial suposto de 333 ms. [norma: RFC 9002]
- Mantenha viva com PING. A RFC 9308 sugere ~30 s; use 15 a 25 s se o servidor precisa alcançar o cliente a qualquer hora.
- **De 3% a 5% das redes barram UDP: tenha volta para TCP.**
- Custa mais CPU que TCP no servidor: criptografia por pacote e menos ajuda da placa. GSO reduz.
- Balanceador que separa por IP e porta quebra a migração: precisa olhar o identificador.

Em Rust: `quinn` (QUIC), `s2n-quic`, `h3`.

## Do servidor para o cliente, na hora

| | Sentido | Bom para | Cuidado |
|---|---|---|---|
| **WebSocket** | dois | chat, sinalização, jogo leve | uma conexão TCP: bloqueio de cabeça de fila; você cuida de reconectar |
| **SSE** | servidor → cliente | avisos, progresso, texto de IA | texto só; no HTTP/1.1, 6 conexões por domínio no navegador; reconecta sozinho |
| **Long polling** | servidor → cliente | rede que barra o resto | mais pedidos |
| **WebTransport** | dois, com fluxos e datagramas | tempo real no navegador sem WebRTC | rascunho 17 (11/2026), em última chamada do grupo de trabalho; poucos proxies levam |
| **WebRTC** | dois, mídia | voz e vídeo | complexo; use biblioteca |

### WebSocket em produção

- Começa como HTTP (`101 Switching Protocols`). Cliente mascara os quadros. Cabeçalho de 2 a 14 bytes. [norma: RFC 6455]
- **Não herda CORS.** O servidor precisa conferir `Origin` e autenticar.
- O navegador não deixa pôr cabeçalho `Authorization`: use bilhete de uso único e curta duração. É o que o Call faz.
- **Código 1006** quer dizer "caiu sem despedida": rede, proxy ou programa morto. 1000 é normal; 1001 é "estou saindo", bom para deploy.
- **Proxy fecha conexão parada.** A Cloudflare fecha por ociosidade, sem publicar o prazo padrão, e também em atualização da rede
  dela; recomenda batimento. [produto] Guias de terceiros citam 100 s; no Call as quedas vinham a cada ~125 s. [nosso] Ping de 20 a 30 s cobre os dois.
- **Reconexão:** espera crescente **com sorteio**, resolver o DNS de novo, e recuperar o que perdeu por identificador ("depois da mensagem X"). Sem sorteio, o
  reinício do servidor traz todos ao mesmo tempo.
- **Cliente lento:** fila limitada por conexão, e desligar quem não acompanha. Sem limite, um cliente ruim come a memória do servidor.
- **Entrega não é garantida** pelo WebSocket: o que estava no caminho na queda se perde. Grave antes de difundir.

### WebTransport e MoQ

Media over QUIC (MoQ) é publicar e assinar mídia sobre QUIC, com relés, mirando grande escala com atraso baixo. Em 11/2026 estava no **rascunho 23**.
[IETF] Acompanhe; não construa produto nele sem aceitar refazer.

## Proxies, balanceadores e CDN

- **Camada 4** repassa conexões, rápido e cego. **Camada 7** entende HTTP: roteia por caminho, termina o TLS, tenta de novo.
- Atrás de proxy, o IP do cliente vem em cabeçalho (`X-Forwarded-For`, `CF-Connecting-IP`). **Só confie se a conexão veio do seu proxy**; senão, qualquer
  um forja.
- Cada salto tem **seu** prazo de ocioso e de tamanho de corpo. O menor vale.
- CDN reduz latência de duas formas: conteúdo perto, e TCP e TLS terminados perto.
- Servir **vídeo** pela rede da Cloudflare é vedado nos planos Free, Pro e Business, salvo serviços pagos próprios. [produto]

## Prazos e novas tentativas

- **Toda chamada de rede tem prazo.** Um para conectar (1 a 3 s) e um total. Escolha pelo percentil alto do serviço (p99,9), não por chute. [produto: AWS]
- Tentar de novo **multiplica carga**: 3 tentativas em 5 camadas viram 243 vezes no banco. Tente numa camada só. [produto: AWS]
- Espera: dobra a cada falha, com teto e **sorteio**.
- Só repita o que é **idempotente**. Para criar algo, mande uma chave única e descarte a repetição no servidor.
- Prazo do cliente maior que o do servidor, para receber o erro em vez de desistir antes.

Fontes: [bibliografia.md](bibliografia.md), itens L5, L7, N9, N23 a N33, P3 a P5, P9.
