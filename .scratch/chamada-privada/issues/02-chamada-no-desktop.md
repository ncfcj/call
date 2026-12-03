# A chamada privada no app desktop: ligar, tocar e atender

Status: ready-for-agent
Prioridade: média (11)
Depende de: 01 (a chamada no servidor).

## O que fazer

- **Ligar:**
  - um botão de ligar no cabeçalho da conversa privada. Ele funciona também com o amigo offline:
    a chamada toca os 30 s e alcança o amigo se ele abrir o app nesse meio-tempo.
  - Enquanto toca, a tela da conversa mostra "Chamando Fulano..." com o botão de cancelar.
- **Receber:**
  - em qualquer tela do app, um diálogo "Fulano está ligando" com **Atender** e **Recusar**,
    no estilo dos outros modais;
  - um toque sonoro em loop até atender, recusar ou a chamada desistir;
  - com o app minimizado ou atrás de outra janela, o botão do Call pisca na barra de tarefas
    (`window::request_user_attention`).
  - A notificação do Windows (toast) fica para depois.
- **Em chamada:**
  - o mesmo áudio dos canais de voz: a `Call` do `voice.rs` com a sala da conversa, mudo,
    ensurdecer, Push-to-Talk e os dispositivos escolhidos;
  - o painel de voz embaixo da coluna mostra "Em chamada com Fulano" e o botão de desligar.
- **Uma voz por vez:** entrar num canal de voz de servidor encerra a chamada privada, e atender ou
  ligar encerra o canal de voz em que você estava.
- **A chamada cai**, com o aviso de quem desligou, recusou ou não atendeu, quando chega o
  `CALL_ENDED` ou quando a sala do LiveKit desconecta.
- A web continua congelada: não toca nem atende.

## Como conferir

- Testes de unidade do que for puro no desktop (o texto do aviso de cada `reason`, por exemplo).
- `scripts/teste-desktop-chamada-privada.ps1`, com você no app e um robô por API:
  - o robô liga: o diálogo e o toque aparecem, e com o app minimizado a barra pisca;
  - recusar, atender e deixar desistir;
  - você liga e cancela;
  - em chamada, entrar num canal de voz encerra a privada;
  - ligar para o robô offline e ele conectar enquanto toca.
- A fala de verdade (falar e ouvir, mudo e PTT) precisa de duas contas em duas máquinas, ou de
  duas instâncias. O script diz como.
- Regressão: `teste-desktop-voz.ps1` e `teste-desktop-ptt.ps1`.

## Comments
