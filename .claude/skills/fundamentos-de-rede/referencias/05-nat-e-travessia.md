# 05. NAT, portas e travessia

Conteúdo: o que o NAT faz · tipos · prazos · abrir porta · hairpin · CGNAT · STUN, TURN e ICE · hole punching ·
túneis · tabela de decisão.

## O que o NAT faz

Um IP público para muitos aparelhos. Na saída, o roteador troca `192.168.0.10:51000` por `203.0.113.7:40001` e anota. A
resposta que chega em `203.0.113.7:40001` volta para o PC. Sem anotação, o pacote de fora não tem dono e é descartado.

São **duas** coisas que costumam vir juntas:

- **Mapeamento:** que porta externa representa cada conversa interna.
- **Filtragem:** de quem se aceita pacote naquela porta.

NAT **não é** firewall por projeto; o efeito de barrar é consequência. No IPv6 não há NAT, e a proteção precisa vir de regra.

## Tipos, no vocabulário certo

Os nomes antigos (*full cone*, *restricted*, *symmetric*) misturam as duas coisas. A RFC 4787 separa:

| Comportamento | Mapeamento | Filtragem |
|---|---|---|
| Independente do destino | mesma porta externa para todos os destinos | aceita de qualquer um |
| Depende do endereço | porta nova por IP de destino | só dos IPs com quem já falou |
| Depende de endereço e porta | porta nova por destino completo ("**simétrico**") | só do par exato |

- A norma **exige** mapeamento independente do destino, porque é o que faz o furo de NAT funcionar, e **recomenda** a
  filtragem independente (ou por endereço, se a prioridade for segurança). [norma: RFC 4787, REQ-1 e REQ-8]
- **Os dois lados simétricos: não há conexão direta previsível.** Só com relé.
- Um lado simétrico e o outro que aceita de qualquer porta: funciona.

**Descobrir o seu:** pergunte a dois servidores STUN **pelo mesmo socket**. Portas iguais: mapeamento independente.
Diferentes: simétrico.

## Prazos: a memória do NAT

| Tráfego | A norma pede | Na vida real |
|---|---|---|
| UDP parado | mínimo de 2 min; 5 min recomendados; pode ser menos para portas de destino até 1023, como a 443 [RFC 4787] | pode expirar em 30 s [RFC 9308] |
| TCP estabelecido parado | mínimo de 2 h 4 min [RFC 5382] | muitos aparelhos e proxies cortam bem antes |
| TCP abrindo ou fechando | mínimo de 4 min [RFC 5382] | menos |

**Para manter aberto:**

- O pacote de **dentro para fora** é o que renova com certeza. O de fora para dentro pode não renovar.
- UDP: um pacote a cada **15 a 25 s**, para ter folga sobre os NATs que soltam em 30 s. Mais que um a cada 15 s é abuso. [norma: RFC 8085] O WireGuard sugere 25 s.
- WebSocket: ping da aplicação a cada 20 a 30 s. Proxies também têm prazo próprio.
- O *keepalive* padrão do TCP começa em **2 horas**: não serve para isso sem ajuste.

## Abrir porta

1. O servidor precisa de **IP local fixo** (reserva no DHCP).
2. No roteador: porta externa, protocolo certo (**TCP e UDP são regras diferentes**) e IP e porta internos.
3. Firewall do sistema: liberar a mesma porta e o mesmo protocolo.
4. O programa precisa escutar em `0.0.0.0` ou no IP da LAN, e não só em `127.0.0.1`.
5. **Testar de fora**, por exemplo pelo celular em 4G. De dentro, o resultado engana, por causa do hairpin.

**UPnP e PCP** abrem a porta sozinhos, a pedido do programa. Cômodo, e um risco: qualquer programa da LAN também pode.
**DMZ** do roteador expõe a máquina inteira: evite.

UDP não responde a teste de porta como o TCP: porta aberta e porta filtrada parecem iguais (silêncio). Teste com o protocolo
de verdade, ou capture na chegada.

## Hairpin (NAT loopback)

PC de casa acessa o servidor de casa pelo IP **público**. O roteador precisa devolver o pacote para dentro e trocar também a
origem. A norma exige [RFC 4787, REQ-9]; muitos roteadores domésticos ignoram.

**Sintoma:** de fora funciona, de dentro não. **Saídas:**

- Anunciar também o IP local (no ICE, mais um candidato *host*). É o que o Nexus faz.
- DNS interno que responde o IP local (*split horizon*).
- Trocar o roteador, ou fazer um NAT de laço por regra.

## CGNAT

Um segundo NAT, do provedor. Como detectar: capítulo 03 (compare o IP da WAN com o público). **Dois roteadores em casa
dão o mesmo sinal**, e aí a solução é modo bridge. Você não controla, então **encaminhar porta em casa não adianta**. A norma pede que o CGNAT ofereça
PCP ao assinante [RFC 6888, REQ-9]; na prática, raramente está disponível.

Saídas, da mais simples à mais trabalhosa: pedir IP público ao provedor; IPv6; túnel de saída (Cloudflare Tunnel, WireGuard até
um servidor alugado); hospedar fora.

## STUN, TURN e ICE

| Peça | O que faz | Custo |
|---|---|---|
| **STUN** | Responde "eu te vejo como IP:porta" | um pacote; quase zero |
| **TURN** | Repassa toda a mídia por um servidor público | banda de tudo que passa, e mais um salto |
| **ICE** | Junta candidatos, testa os pares e escolhe o melhor | alguns RTTs no começo |

**Candidatos** e preferência recomendada: *host* (IP local, 126), *peer-reflexive* (110), *server-reflexive* (visto pelo STUN,
100), *relay* (TURN, 0). [norma: RFC 8445]

- **ICE-lite:** o lado com IP público só responde aos testes. É o caso do Nexus. Menos estado, menos código; mas quem inicia é
  sempre o cliente. A norma pensa no lite para quem tem IP público e um candidato por família; o Nexus, atrás de porta
  encaminhada e com vários candidatos, foge dela de propósito, por causa do hairpin.
- **O teste também é o furo** (ICE completo dos dois lados). Cada lado manda ao outro; o primeiro pacote abre o próprio NAT.
- **Consentimento:** depois de conectado, o ICE verifica a cada ~5 s (4 a 6) se o outro ainda aceita. Sem resposta válida por
  30 s, para de mandar. [norma: RFC 7675] Isso mantém o NAT aberto e evita inundar quem saiu. **Só o lado completo faz isso.** O
  servidor ICE-lite precisa perceber sozinho o silêncio do cliente e parar.
- **ICE restart:** nova coleta sem derrubar a sessão. É o remédio para troca de rede (Wi-Fi para 4G).
- STUN usa a porta 3478 (UDP e TCP) e 5349 com TLS. [norma: RFC 8489]
- **TURN em TCP ou TLS** salva redes que bloqueiam UDP, ao custo de TCP embaixo da mídia. TURN por TLS na 443 é o que
  mais passa em rede de empresa.
- Permissão no TURN dura 5 min, e a alocação, 10 min, se não renovadas. [norma: RFC 8656]
- **O cliente também precisa saber usar TURN**: subir o servidor não basta. E o relé em casa não poupa o upload.
- **TURN precisa de credencial de curta duração.** Aberto, vira relé gratuito para abuso.

**Precisa de TURN se o servidor tem IP público?** O papel de "endereço que todos alcançam" já é do servidor. O TURN (ou ICE-TCP)
só ajuda quem está em rede que **bloqueia UDP**, uns 3% a 5% das redes [norma: RFC 9308], fora as que barram só portas incomuns.

## Hole punching em UDP

1. A e B descobrem seus endereços externos por STUN.
2. Trocam esses endereços por um servidor de sinalização.
3. Os dois mandam ao mesmo tempo. O primeiro de A é barrado por B, mas **abriu o NAT de A**. O de B então entra.

Falha com NAT simétrico dos dois lados; com simétrico de um lado e filtro por endereço **e porta** do outro; com UDP bloqueado; e às vezes entre dois clientes do mesmo CGNAT sem hairpin. Em TCP
existe (abertura simultânea), e é bem menos confiável.

P2P também **mostra o IP de um ao outro**. Em chat entre desconhecidos, isso é problema de privacidade.

## Túneis

| Túnel | Bom para | Cuidado |
|---|---|---|
| **Cloudflare Tunnel** | publicar HTTP e WebSocket sem abrir porta | não leva a mídia UDP de um cliente comum; **vídeo é vedado** nos planos Free, Pro e Business |
| **WireGuard** | acesso privado entre máquinas suas | cada pessoa precisa do cliente; MTU 1420 |
| **VPN em malha** (Tailscale e afins) | WireGuard com travessia pronta | depende do serviço de coordenação |
| **SSH -L / -R** | acesso pontual a uma porta | só TCP; todos os canais dividem uma conexão, e uma perda trava todos |

- O `cloudflared` **sai** para a porta 7844, UDP (QUIC) ou TCP (HTTP/2). Nenhuma porta de entrada. [produto: Cloudflare]
- A regra de vídeo vale também para nomes públicos do túnel. Rota de rede privada é isenta, mas exige o cliente da Cloudflare em
  cada aparelho: serve para administrar, não para os usuários. [produto: Cloudflare, *Delivering videos*] **Tela e câmera não devem
  passar pelo túnel**; a sinalização, sim.
- **TCP dentro de TCP** (*TCP meltdown*): duas retransmissões brigam quando há perda. É o caso de VPN sobre TCP e de `ssh -w`; o `-L` e o `-R` não. Prefira túnel em UDP.

## Qual saída usar

| Situação | Escolha |
|---|---|
| Servidor em casa, IP público | encaminhar **só** a porta necessária |
| Servidor em casa, CGNAT, só web | túnel de saída |
| Servidor em casa, CGNAT, com mídia UDP | 1º IP público do provedor. 2º servidor de mídia num VPS em São Paulo. 3º VPS só de entrada, com WireGuard até a casa: soma um salto e **continua gastando o upload de casa**. IPv6 só complementa: não atende quem tem só IPv4 |
| Administrar o servidor | VPN ou LAN; nunca porta aberta de SSH ou banco |
| Usuário em rede que bloqueia UDP | TURN sobre TLS na 443, ou ICE-TCP |
| Usuário em NAT simétrico, servidor público | nada: o cliente sai, e o servidor responde ao endereço visto |

Fontes: [bibliografia.md](bibliografia.md), itens N5, N6, N11 a N13, N15, P3 a P5, P13.
