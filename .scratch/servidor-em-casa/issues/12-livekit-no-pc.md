# O LiveKit no PC, no lugar do LiveKit Cloud

Status: ready-for-human
Tipo: código no git (o serviço `livekit` do `compose.yaml`, `livekit.yaml`, `livekit.sh`, o teste)
e execução pelo dono (roteador, WSL, túnel)
Blocked by: 10 (entra depois da virada)

## Por quê

Decisão 3 da spec, revista em 05/12/2026: o dono quer o LiveKit rodando no PC, como parte do
compose. A virada (issue 10) acontece com o LiveKit Cloud; a troca vem depois, porque as salas de
voz não guardam nada: trocar é mudar o `LIVEKIT_URL` e as chaves no `call.env` e recriar o server,
e voltar é o mesmo comando ao contrário. Sem release.

## O que já está no git

- O serviço `livekit` no `compose.yaml`, no perfil `livekit`, com a imagem fixada; o `comum.sh`
  liga o perfil quando o `~/call-env/livekit.env` existe.
- A sinalização (7880) só na rede do compose, para o túnel; a mídia em 7882/UDP (uma porta,
  multiplexada) e 7881/TCP.
- O webhook vai direto ao `http://server:3000/livekit/webhook`, assinado com a chave do
  `livekit.env`. O passo do webhook no painel do LiveKit Cloud deixa de existir.
- `deploy/wsl/livekit.sh ligar | estado | salas`. Sem volta ao LiveKit Cloud: decisão do dono em
  05/12/2026, para não depender dos minutos da nuvem.
- O painel da voz: Prometheus e Grafana no perfil `livekit`, o Grafana na porta 3001, aberto
  só para a rede de casa (LEIA.md, seção 6.6).
- `scripts/teste-livekit.sh` e a seção 6 do `deploy/wsl/LEIA.md`.

## Feito em 05/12/2026

- `livekit.sh ligar` no PC: o server entrega `wss://livekit.callserver.com.br`.
- O nome `livekit.callserver.com.br` -> `http://livekit:7880` no túnel; um token assinado com a
  chave do PC é aceito por ele.
- O `.wslconfig` já está em `networkingMode=mirrored`, e as regras do firewall do Windows existem.

## O que falta (dono)

- ~~Conferir o IP da WAN no roteador~~: feito em 05/12/2026, o IP da WAN é o público (sem CGNAT).
  Ele é dinâmico: muda de tempos em tempos (veja os riscos).
- IP do PC reservado no DHCP, 7882/UDP e 7881/TCP encaminhadas no roteador.
- As regras do firewall do **Hyper-V** (o do WSL espelhado bloqueia tudo que chega), e conferir
  de novo com o `conferir-call-pc.ps1` que as portas 3000 e 5432 continuam fechadas na rede de casa.
- O teste com alguém de fora de casa.

## Riscos e o que ainda falta decidir

- **O IP de casa muda:** o LiveKit descobre o IP público só ao subir. Falta um verificador (um
  timer do systemd que compare o IP atual com o anunciado e reinicie o `livekit`).
- **Dentro de casa:** sem NAT loopback no roteador, o app no próprio PC ou na mesma rede pode não
  alcançar o IP público. Se acontecer, anunciar também o IP da rede de casa
  (`rtc.node_ip`/`rtc.ips` no `livekit.yaml`).
- **Rede restritiva:** quem não sai por UDP nem pela 7881/TCP não entra na voz. Um TURN em 443/TLS
  resolveria, mas pede um nome sem o proxy do Cloudflare apontando para o IP de casa.
- **Banda de subida:** cerca de 40 kbit/s por fluxo de voz para cada ouvinte; vídeo e tela pesam
  muito mais.
- **O IP de casa fica visível** a quem entra na voz.
- **Docker com o WSL em modo mirrored:** testar que as portas publicadas pelo Docker aparecem na
  rede de casa (o teste daqui roda no modo padrão).

## Como conferir

- `scripts/teste-livekit.sh` com "Tudo certo".
- Com o LiveKit ligado: duas pessoas, uma de fora de casa, entram no mesmo canal de voz, se ouvem,
  e a lista de quem está na voz atualiza (o webhook) ao entrar e sair.
- O painel em `http://localhost:3001` mostra a sala e as pessoas enquanto a voz está aberta.
