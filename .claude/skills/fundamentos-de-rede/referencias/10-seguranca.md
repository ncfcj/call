# 10. Segurança de rede

Conteúdo: modelo de ameaça · ataques por camada · DDoS e amplificação · firewall · o que expor · VPN · sinalização e mídia · lista para
servidor em casa.

Objetivo: **defender o que é nosso**. Teste de ataque, só em máquina própria ou com autorização.

## De quem você se defende

| Posição do atacante | Pode | Não pode, se houver TLS/SRTP bem feito |
|---|---|---|
| Fora do caminho | varrer portas, inundar, forjar origem em UDP | ler ou responder no lugar de alguém |
| Na sua LAN | tudo acima + ARP, DHCP e mDNS falsos | ler o conteúdo |
| No caminho (provedor, Wi-Fi público) | ver com quem, quando e quanto; barrar, atrasar | ler ou alterar o conteúdo |
| Dentro do servidor | tudo | ler, se for cifrado de ponta a ponta |

**LAN não é lugar seguro.** A televisão e a lâmpada estão nela. Autentique também o serviço interno.

## Ataques e respostas

| Camada | Ataque | Resposta |
|---|---|---|
| 2 | ARP falso, DHCP falso | separar redes; TLS dentro da LAN |
| 3 | origem forjada | filtro de entrada no provedor (BCP 38); **nunca confiar no IP como identidade** |
| 4 | inundação de SYN | SYN cookies (padrão do Linux) |
| 4 | inundação de UDP | filtrar antes do enlace; em casa **não há defesa local** contra enlace cheio |
| 7 | muitos pedidos caros | limite por conta e por IP; prazo; tamanho máximo |
| 7 | conexão lenta que nunca termina | prazo de cabeçalho e de corpo; limite de conexões |
| DNS | resposta falsa | DNSSEC, DoH; TLS pega a troca |

## Amplificação: não seja a arma

UDP deixa forjar a origem. O atacante pede pouco em nome da vítima, e o servidor manda muito para ela.

| Serviço | Fator de amplificação |
|---|---|
| Memcached | 10.000 a 51.000 |
| NTP (monlist) | 556,9 |
| CharGEN | 358,8 |
| CLDAP | 56 a 70 |
| DNS aberto | 28 a 54 |
| SSDP (UPnP) | 30,8 |

[órgão: CISA, TA14-017A]

**Regra para qualquer protocolo UDP nosso:**

1. Endereço desconhecido só recebe resposta **menor ou igual** ao que mandou. O QUIC limita a 3 vezes até validar. [norma: RFC 9000]
2. Prove que o endereço é real (ida e volta com um segredo) antes de mandar mídia ou guardar estado grande.
3. Descarte cedo e barato: cheque o formato antes de criptografia cara.
4. Limite por origem, com teto de memória.

O ICE **completo** cumpre o item 2: testa o endereço com senha e renova o consentimento (capítulo 05). O **ICE-lite não**: só responde, e pedido
válido prova que o outro sabe a senha, não que recebe naquele endereço. Num servidor ICE-lite, quem prova o endereço inicial é a ida e volta do DTLS, e a
troca de endereço no meio da conversa merece verificação própria. [norma: RFC 7675]

## DDoS em casa

Um ataque de 1 Gbps numa casa de 500 Mbps enche o enlace **antes** do seu roteador. Firewall local não ajuda.

- **Não mostrar o IP** é a principal defesa: web e sinalização atrás de proxy ou túnel.
- A mídia UDP direta mostra o IP a quem entra na sala. Só entregue candidatos a quem está **autenticado e é membro**.
- Plano: como trocar o IP (reiniciar a sessão PPPoE costuma bastar), e um servidor de mídia fora pronto para subir.

## Firewall

- **Com estado:** deixa voltar a resposta do que saiu. Regra geral: **negar entrada, liberar por exceção**, com porta, protocolo e, se der, origem.
- Regra restrita à LAN: `192.168.x.0/24`, nunca "qualquer".
- **Saída** também: num servidor invadido, limita o estrago.
- Cada camada tem o seu: roteador, sistema, hipervisor, contêiner. "Liberei e não entra" costuma ser a segunda.
- O **Docker** escreve regras próprias e publica portas passando por cima de regras simples do sistema. `127.0.0.1:3000:3000` limita à máquina. Detalhes na skill `fundamentos-linux`.

## O que expor

| Serviço | Internet? |
|---|---|
| Web e API com autenticação | sim, atrás de proxy ou túnel, com TLS |
| Porta de mídia UDP | sim, só ela |
| SSH | não; LAN ou VPN, só chave |
| Banco, Redis, Prometheus, Portainer, API do Docker | **nunca** |
| Painel do roteador | nunca pelo lado da WAN |

Porta trocada (SSH na 2222) reduz ruído no log. Não é proteção.

## VPN

**WireGuard**: UDP, chaves públicas trocadas antes, código pequeno. [estudo: Donenfeld, 2017]

- **Não responde** a pacote não autenticado: a porta parece fechada numa varredura.
- Cada par tem uma lista de IPs permitidos, que é rota e filtro ao mesmo tempo.
- Aprende o endereço novo do par sozinho: troca de Wi-Fi para 4G sem cair.
- Troca de chave a cada ~2 min.
- Atrás de NAT: `PersistentKeepalive = 25` no lado que está atrás.

VPN comercial esconde o destino do provedor e passa a confiança à empresa da VPN. Não melhora a segurança de um site que já usa TLS.

## Sinalização e mídia

- `wss://` sempre. `Origin` conferido. Bilhete ou token **curto**, de uso único quando na URL (URL vai para log).
- Token de sala: diz a sala, a pessoa e o que pode, com validade de minutos.
- Avisos entre serviços: assinatura (HMAC) do corpo, com horário para barrar repetição. Compare em tempo constante.
- Limite: tamanho de mensagem, mensagens por segundo, salas por pessoa.
- **Segredo nunca em log.** Cuidado com log de URL e de cabeçalho.

## Lista para servidor em casa

- [ ] Só as portas necessárias abertas no roteador, e UPnP desligado.
- [ ] Firmware do roteador atualizado; senha de administrador trocada; painel fechado na WAN.
- [ ] Web por túnel ou proxy; o IP de casa fora do DNS público.
- [ ] SSH só com chave e só da LAN ou VPN.
- [ ] Nenhum serviço interno em `0.0.0.0` sem regra que o limite.
- [ ] IPv6 conferido **à parte**: a regra do IPv4 não vale para ele.
- [ ] Servidor em rede separada dos aparelhos da casa, se o roteador permitir.
- [ ] Varredura de fora (`nmap` a partir de outra rede, no próprio IP) confirma o que está aberto.
- [ ] Cópia de segurança fora de casa, testada.

Fontes: [bibliografia.md](bibliografia.md), itens A10, N9, N12, N40, P3, P10.
