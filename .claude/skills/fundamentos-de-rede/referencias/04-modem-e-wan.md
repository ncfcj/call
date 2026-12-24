# 04. Modem, acesso e WAN

Conteúdo: quem é quem na caixa do provedor · tecnologias de acesso · fibra PON · cabo · móvel e satélite · PPPoE ·
IP público, dinâmico e CGNAT · regras do Brasil · hospedar em casa.

**WAN** é a rede que liga lugares distantes. Para uma casa, é tudo do outro lado do modem.

## Quem é quem

A "caixa da internet" junta vários aparelhos. Saber qual função falhou evita trocar a peça errada.

| Função | Camada | O que faz |
|---|---|---|
| **Modem / ONT** | 1 e 2 | Converte o sinal da rua (luz, coaxial, par, rádio) em Ethernet |
| **Roteador** | 3 | Liga a LAN à WAN; escolhe o caminho |
| **NAT** | 3 e 4 | Faz muitos aparelhos dividirem um IP |
| **Firewall** | 3 e 4 | Barra o que não foi pedido |
| **DHCP e DNS** | 7 | Dá endereços e repassa perguntas de nome |
| **Switch** | 2 | As portas LAN |
| **Ponto de acesso** | 1 e 2 | O Wi-Fi |

"Modem" vem de *modulador-demodulador*: põe bits numa portadora analógica. Na fibra o nome certo é **ONT** (ou ONU),
mas todos chamam de modem.

**Modo bridge:** a caixa vira só modem, e o seu roteador recebe o IP público. **Dois roteadores em série** sem bridge
dão **NAT duplo**: porta precisa ser encaminhada nos dois, e UPnP não resolve.

## Tecnologias de acesso

| Tecnologia | Meio | Taxas do padrão (desce / sobe) | Latência típica do acesso |
|---|---|---|---|
| **GPON** (G.984) | fibra dividida | 2,488 / 1,244 Gbps **por porta, entre todos** | poucos ms no acesso; 10 a 20 ms até o servidor de medição |
| **XGS-PON** (G.9807) | fibra dividida | 9,953 / 9,953 Gbps por porta | idem |
| **DOCSIS 3.1** | coaxial | até ~5 / 1,7 Gbps por modem | 15 a 40 ms |
| **DOCSIS 4.0** | coaxial | até ~10 / 6 Gbps | menor que o 3.1 |
| **VDSL2** | par telefônico | dezenas a 100+ Mbps, cai com a distância | 30 a 65 ms (DSL em geral) |
| **4G / 5G** | rádio | muito variável | dezenas de ms, com jitter alto |
| **LEO** (Starlink) | satélite baixo | variável | mediana de 33 ms nos EUA, no pico |
| **GEO** | satélite a 35.786 km | variável | 477 ms só de física; ~600 na prática |

[norma: ITU-T para PON; produto: CableLabs e Starlink, 2024; livro: HPBN, com dados da FCC, para fibra, cabo e DSL; conta para GEO]

## Fibra: como o PON funciona

- Uma porta da central (**OLT**) serve dezenas de casas (32 a 128 é comum) por **divisores passivos**, sem energia no
  caminho.
- **Descida:** a OLT transmite para todos; cada ONT só abre o que é seu, cifrado.
- **Subida:** todos dividem a mesma cor de luz, então cada ONT só fala na sua **vez** (TDMA). A ONT informa quanto tem na
  fila e a OLT distribui as vezes (DBA). Efeito: a subida ganha de fração de milissegundo a poucos ms, com jitter, mesmo
  em rede vazia.
- **Contenção.** Um GPON com 64 casas de 500 Mbps vendeu 32 Gbps sobre 2,488. Funciona porque quase ninguém usa tudo
  ao mesmo tempo. [conta]
- **Sinais de defeito:** potência óptica fora da faixa. No GPON comum, o recebido costuma ficar entre -8 e -27 dBm;
  perto de -27 ou abaixo, instável. [prática] Luz vermelha (LOS) é falta de sinal: é com o provedor. Fibra dobrada ou
  conector sujo causa perda intermitente.

## Cabo (DOCSIS)

- O coaxial é dividido pelo bairro. A subida pede vez e espera a concessão, o que explica a latência maior que a da fibra.
- Upload historicamente bem menor que o download, porque pouca faixa do cabo foi reservada a ele.
- Ruído elétrico entra no cabo e causa perda sem congestionamento.

## Rede móvel e satélite

- **Móvel:** a camada de rádio reenvia por conta própria (HARQ), então perda vira jitter. O aparelho parado dorme, e o
  primeiro pacote custa mais. Quase sempre há CGNAT. A troca de torre causa pausa e pode mudar o IP: é aqui que o
  *ICE restart* e a migração do QUIC valem.
- **LEO:** latência boa, mas com trocas de satélite e variação. Usa CGNAT nos planos comuns.
- **GEO:** a física impede conversa natural.

## PPPoE

- Leva uma sessão PPP, com usuário e senha, dentro da Ethernet. Comum em fibra no Brasil.
- Gasta 8 bytes: **MTU de 1492**. [norma: RFC 2516] Há extensão para voltar a 1500, se os dois lados aceitarem.
  [norma: RFC 4638]
- Roteador fraco perde vazão com PPPoE, porque a aceleração de hardware nem sempre cobre.
- Sessão caiu e voltou: em geral, **IP público novo** e NAT zerado. Toda conexão aberta morre.

## IP público: três situações

| Situação | Recebe conexão de fora? | O que fazer |
|---|---|---|
| Público e fixo | sim | encaminhar a porta |
| Público e dinâmico | sim, até mudar | DNS dinâmico, ou descobrir por STUN e anunciar |
| **CGNAT** | **não** em IPv4 | pedir IP público, usar IPv6, túnel de saída ou servidor fora |

O IPv4 acabou, então o provedor divide. O CGNAT precisa saber limitar portas por assinante, e muitos provedores limitam. [norma: RFC 6888] Com 1.024 portas
por cliente, um IP serve ~63 casas. [conta] Quem abre muitas conexões (P2P, muitas abas) esbarra no limite, e as novas
falham enquanto as antigas funcionam.

## Regras e contexto do Brasil (confira a data)

- **Qualidade.** O regulamento é a Resolução 717/2019 (RQUAL). Os valores estão na Resolução Interna 444, de 23/06/2025.
  Para banda larga fixa, o corte é **latência de ida e volta de 80 ms (IND5), variação de 40 ms (IND6) e perda de 2%
  (IND7)**. São limites para avaliar a operadora, não alvo de projeto: 2% de perda já estraga tela e derruba TCP.
- **Medição oficial:** SIMET, do NIC.br. Use com cabo. Serve de prova em reclamação.
- **CGNAT e porta lógica.** O Decreto 12.975, de 20/05/2026, passou a exigir a guarda da porta de origem junto do IP
  quando necessária para identificar o terminal. [análise: transmitter.com.br, 2026] Para nós: registro de acesso só com
  o IP não identifica uma pessoa atrás de CGNAT; guarde também a **porta** e a hora com fuso. Para obrigação legal,
  confira o texto do decreto com um advogado.
- **IPv6.** Em 08/2026 a Anatel ampliou as exigências, com prazo até 02/2027 para as grandes e 05/2027 para as pequenas:
  endereço ao usuário final e, sob pedido, ao menos um /56 residencial. [imprensa: Café com Bytes, 31/08/2026]
- **Contrato.** Plano residencial pode proibir servidor ou barrar portas de entrada (25, 80 e 443 são as mais citadas). Leia o
  contrato e teste de fora.

## Hospedar em casa: o que muda

| Ponto | Consequência |
|---|---|
| Upload é o teto | tela para 5 pessoas a 25 Mbps = 125 Mbps de **subida** |
| IP muda | precisa descobrir e anunciar o novo |
| O IP aparece para quem conecta direto | revela provedor e região; vira alvo de DDoS, que derruba a casa inteira |
| Um só enlace, um só roteador, energia da casa | sem redundância: nobreak para modem, roteador e servidor |
| A família usa a mesma rede | download de um atrapalha a voz de todos sem controle de fila (capítulo 07) |

**Medir antes de prometer:** upload no cabo, na hora de pico, por alguns minutos, com ping ao mesmo tempo.

Fontes: [bibliografia.md](bibliografia.md), itens L5, N4, N17, N18, B1 a B6, P1, P2.
