# 14. A rede do Call e do Nexus

Retrato de 23/12/2026, tirado do código e de `deploy/wsl/LEIA.md`. **Confira antes de usar**: se divergir, o repositório vale. Repositório público: não ponha aqui IP
público, segredo ou dado de usuário.

## O caminho

```
App desktop ──HTTPS / WSS──► Cloudflare ──túnel (saída, 7844)──► cloudflared ──► call-server:3000 ──► Postgres
     │                                                                              │
     │  sinalização /nexus/rtc (WSS), repassada pelo server ────────────────────────► nexus:7890
     │
     └──────── mídia: UDP direto, porta 7892 (ICE, DTLS, SRTP) ──► roteador ──► nexus
```

| Trecho | Transporte | Por que assim |
|---|---|---|
| Chat, API, sinalização | TCP + TLS, pelo túnel | nenhuma porta de entrada, IP de casa fora do DNS |
| Mídia | UDP direto | atraso mínimo; o túnel não leva UDP de cliente comum, e o contrato veda vídeo |
| Server ↔ Nexus | rede interna do compose, avisos com HMAC | não sai da máquina |
| Banco | só rede interna | nunca publicado |

## Decisões que já existem

- **SFU próprio** (Nexus) sobre `str0m`, ICE-lite, **uma** porta UDP para todos: um encaminhamento no roteador, e separação pelo endereço e pelo `ufrag` do STUN.
- **Vários candidatos** (desvio consciente da RFC 8445, capítulo 05)**:** IP público (via STUN ao subir, e de novo a cada 10 s), IP do PC na LAN e o do contêiner. Motivo: o roteador da casa **não faz hairpin**.
- **Taxa da tela:** `largura × altura × fps ÷ 20` (`desktop/src/screen.rs`). 4K60 ≈ 25 Mbps; 1080p60 ≈ 6,2 Mbps. É teto: cai quando a rede aperta.
- **P2P: descartado** em 23/12/2026.
- **Sala de até 10 pessoas.** A tela só vai a quem assiste. Cada receptor tem a própria taxa.
- **A chamada só acaba** se a pessoa sai, fecha o app ou fica sem internet. Reconexão de 0,5 s a 8 s, por até 10 min.
- **Ping de 20 s** na sinalização da voz (conexão separada da do chat): sem ele, o proxy fechava a conexão parada e a sala caía a cada ~2 min.
- **Voz a ~192 kbps** com cópia do quadro anterior, sem depender de reenvio.
- WebSocket do chat: bilhete de uso único de 30 s, `Origin` conferido, 64 KB por mensagem, batimento de 30 s, queda aos 60 s, fila de 256 eventos por conexão.

## Limites conhecidos

| Limite | Efeito | Quando importa |
|---|---|---|
| Upload da casa | teto de espectadores (capítulo 13) | mais de uma tela ao mesmo tempo |
| IP público pode mudar | quem está fora de casa fica ~15 s sem mídia (o tempo de o ICE perceber) e volta sozinho com o IP novo. Testado em simulação; falta ver numa troca real | troca de IP do provedor |
| **Sem TURN nem ICE-TCP** | quem está em rede que barra UDP não tem voz | rede de empresa e escola, ~3% a 5% das redes |
| A mídia mostra o IP de casa a quem entra na sala | alvo possível de DDoS | sala com desconhecidos |
| O Nexus escuta só em IPv4 (`NEXUS_UDP: 0.0.0.0:7892`) | IPv6 não contorna CGNAT sem mudar código e configuração | provedor com CGNAT |
| Uma instância do server e do Nexus | reinício derruba a sinalização; o app volta sozinho | deploy |
| O Nexus vê a mídia aberta | não há sigilo de ponta a ponta | se virar requisito: SFrame |

## Perguntas prontas

- **"Não entra na voz, mas o chat funciona."** O TCP passa, o UDP não. Veja: rede do usuário barra UDP? Se for alguém na casa do servidor, qual candidato foi escolhido?
  **Decida em 2 minutos:** o mesmo PC pelo 4G. Funcionou? A rede dele barra UDP: hoje a saída é outra rede ou VPN permitida; a definitiva é TURN sobre TLS na 443, com
  suporte no `nexus-cliente`. Não funcionou? Capture a 7892/UDP no servidor enquanto ele entra. Se ninguém entra: porta 7892/UDP no roteador, nos dois firewalls, e IP público de verdade.
- **"Todo mundo caiu junto."** Hora do deploy, reinício, IP público, túnel. Não é a rede dos usuários.
- **"Só um trava."** É a rede ou a máquina dele: ping sob carga, Wi-Fi, e os números daquela pessoa no Nexus.
- **"A tela trava ou atrasa."** Skill `udp-tela-em-tempo-real`.
- **"Quantas pessoas aguenta?"** Capítulo 13, com o upload medido no pico.
