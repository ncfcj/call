# 13. Decisões

Conteúdo: como decidir · protocolo · topologia · onde hospedar · conexão longa · capacidade · prazos · listas de conferência · más ideias comuns.

## Como decidir

Responda por escrito, nesta ordem:

1. **Prazo.** O dado velho ainda serve? Por quanto tempo?
2. **Perda.** O que acontece se faltar um pedaço?
3. **Sentido e forma.** Um para um, um para muitos, muitos para muitos? Quem inicia?
4. **Volume.** Pico por pessoa, vezes pessoas, no pior sentido.
5. **Alcance.** Quem precisa conectar, e de que rede: casa, 4G, empresa?
6. **Ameaça.** O que vaza, e quem pode abusar?
7. **Operação.** Quem conserta às 23h? Como volta atrás?

Depois, escolha **o mais simples que atende** e anote o que faria mudar.

## Que protocolo

```
O dado velho perde o valor em menos de ~1 s?
├─ Não → precisa do servidor avisar o cliente?
│        ├─ Não → HTTP
│        └─ Sim → só servidor → cliente? SSE. Dois sentidos? WebSocket
└─ Sim → é voz ou vídeo?
         ├─ Sim → há conversa? WebRTC (ou SRTP sobre UDP). Só assistir? HLS / DASH por CDN
         └─ Não → navegador? canal de dados do WebRTC, ou WebTransport
                  app próprio? QUIC com datagramas
```

| Caso | Escolha | Por quê |
|---|---|---|
| Chat | WebSocket para avisar + HTTP para gravar | nada se perde: quem volta busca o que faltou |
| Presença, digitando | WebSocket, sem gravar | o próximo aviso corrige |
| Arquivo e imagem | HTTP, com `Range` | retoma, passa em CDN |
| Voz | UDP, RTP, Opus | tarde = perdido |
| Tela e câmera | UDP com controle de taxa | idem, com muito volume |
| Mouse em controle remoto | datagrama sem garantia, sempre com a posição **absoluta** | o último vale; perder um não importa |
| Clique e tecla | canal com garantia | perder um é defeito |
| Entre serviços na mesma máquina ou LAN | HTTP simples | depurar é fácil |
| Protocolo próprio sobre UDP | quase nunca | QUIC já resolveu |

## Que topologia

| Situação | Escolha |
|---|---|
| 3 ou mais em voz ou vídeo | SFU |
| 2 pessoas | SFU serve. P2P economiza a banda do servidor e traz: outra pilha de conexão, troca ao entrar o terceiro, IP exposto, falha em NAT simétrico |
| Milhares só assistindo | HLS e CDN |
| Pessoas em continentes diferentes | SFU por região, em cascata |

No Call, **o P2P foi avaliado e descartado em 23/12/2026**: o ganho não paga o risco. Não reabra sem fato novo.

## Onde hospedar

| | Em casa | Servidor alugado (VPS) | Nuvem gerenciada |
|---|---|---|---|
| Custo fixo | energia | baixo a médio | sobe com o uso |
| **Tráfego de saída** | incluso | muitas vezes incluso, com franquia | **caro por GB**: vídeo pesa |
| Upload | limitado e dividido com a casa | 1 Gbps ou mais | grande |
| Queda | energia, provedor, roteador | rara | rara |
| DDoS | derruba a casa | alguma proteção | melhor |
| Latência | ótima para quem está perto | depende da região: exija **São Paulo** | idem |

**Sair de casa quando:** o pico passar de 70% do upload medido; o provedor puser CGNAT; quedas incomodarem; ou houver ataque. **Primeiro passo:** só o servidor de mídia num
VPS em São Paulo; web e banco ficam. É o que tem mais volume e menos estado.

Conta de saída, para comparar preço: `Mbps médios × 0,45 = GB por hora`. Uma tela de 25 Mbps para 4 pessoas = 45 GB por hora. [conta]

## Conexão longa que não cai

- [ ] Batimento da aplicação a cada 20 a 30 s, e desistência em 2 a 3 falhas.
- [ ] Prazo do batimento **menor** que o de todo NAT e proxy no caminho.
- [ ] Reconexão automática: espera de 0,5 s dobrando até um teto, com sorteio.
- [ ] Resolver o DNS de novo e buscar token novo a cada tentativa.
- [ ] Ao voltar: retomar de um ponto conhecido, sem repetir efeito.
- [ ] Servidor avisa antes de sair (1001) no deploy.
- [ ] Separar "a rede piscou" de "a pessoa saiu", com tolerância de alguns segundos.
- [ ] Trocar de rede (Wi-Fi para 4G) testado de verdade.
- [ ] Log do motivo de **toda** queda, nas duas pontas.
- [ ] Só ação da pessoa ou falta total de internet encerra. No Call, é regra.

## Capacidade

1. `taxa no fio = (dado + cabeçalhos) × pacotes por segundo × 8`.
2. Multiplique pelos **receptores**, não pelas pessoas.
3. Compare com o **upload medido no pico**, vezes 0,7.
4. Confira o segundo gargalo: placa de 1 Gbps, CPU por pacote, Wi-Fi de quem recebe.
5. Defina **o que é cortado primeiro** quando faltar: taxa da tela, depois quadros, nunca a voz.

| Upload medido | Útil (70%) | Menos a voz (19) | Espectadores a 25 Mbps (26 no fio) | a 6,2 Mbps (6,5 no fio) |
|---|---|---|---|---|
| 100 Mbps | 70 | 51 | 1 | 7 |
| 300 Mbps | 210 | 191 | 7 | 29 |
| 500 Mbps | 350 | 331 | 12 | 50 |

[conta] Voz no pior caso: 10 pessoas falando. Não inclui reenvio nem o resto da casa. No Call, a sala vai até 10 pessoas, ou 9 espectadores.

## Prazos de partida

| O quê | Valor inicial |
|---|---|
| Conectar TCP | 3 s na internet, 1 s na LAN |
| Pedido HTTP comum | 10 s; envio de arquivo, por progresso e não por total |
| Batimento WebSocket | 20 a 30 s; cai com 2 a 3 falhas |
| Manter NAT UDP | 15 a 25 s |
| Reconectar | 0,5 s → 30 s, dobrando, com sorteio |
| TTL de DNS | 300 s para o que pode mudar; 3600 ou mais para o resto |

[prática] São pontos de partida: ajuste com o p99,9 medido.

## Lista: mudança de rede

- [ ] Funciona de casa, de 4G e de outra casa?
- [ ] IPv4 e IPv6?
- [ ] Com 1% de perda e 100 ms? Com a banda pela metade no meio?
- [ ] MTU de 1420 no caminho?
- [ ] Cliente antigo com servidor novo, e o contrário?
- [ ] O que aparece no log quando falha?
- [ ] Como desfazer em 5 minutos?

## Lista: abrir um serviço para a internet

- [ ] Precisa mesmo? Túnel ou VPN não resolvem?
- [ ] Só a porta e o protocolo certos, nos dois firewalls e no roteador
- [ ] TLS e autenticação antes de qualquer trabalho caro
- [ ] Limites: tamanho, taxa, conexões, prazo
- [ ] UDP: resposta não maior que o pedido até validar o endereço
- [ ] Métrica e alerta
- [ ] Testado de fora

## Más ideias comuns

| Ideia | Por que não |
|---|---|
| "Vamos de UDP porque é mais rápido" | não é; só não espera. Sem controle de taxa, piora tudo |
| "Aumentar o timeout" | esconde a causa e demora mais para falhar |
| "Tentar de novo até dar" | derruba o servidor que já sofria |
| "Aumentar o buffer" | troca perda por atraso |
| "Reduzir a qualidade para todos" | o lento é um: ajuste por receptor |
| "Desligar o firewall para testar" | e esquecer ligado |
| "Bloquear ICMP por segurança" | cria buraco negro de MTU e quebra o IPv6 |
| "É só abrir a porta" | com CGNAT, não adianta |
| "Passar a mídia pelo túnel web" | TCP e proxy no meio, e o contrato da Cloudflare veda vídeo |
| "Migrar o chat para WebTransport" | chat quer entrega e ordem, e o WebSocket já dá; e seria preciso mantê-lo para redes sem UDP. Reveja com a RFC publicada, suporte no túnel e um p99 ruim medido |
| "O ping é bom, então é o código" | meça sob carga primeiro |

Fontes: capítulos citados e [bibliografia.md](bibliografia.md).
