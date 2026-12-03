# Chamadas de áudio privadas, fora de servidores

Status: needs-triage
Prioridade: média (11) — depende das mensagens privadas
Depende de: `mensagens-privadas` (a chamada nasce de uma conversa privada; só entre amigos, ADR 0001)
Bloqueia: a parte privada de `chamada-de-video`

## Objetivo

Ligar para alguém a partir da conversa privada: a outra pessoa vê a chamada chegando, aceita ou
recusa, e as duas conversam com o mesmo áudio dos canais de voz (mudo, ensurdecer, Push-to-Talk,
escolha de dispositivos).

## Escopo inicial

- Chamada 1:1, iniciada pelo botão de ligar na conversa.
- Tocando, aceitar, recusar, cancelar e sem resposta (desiste em 30 s, por exemplo).
- Uma chamada de voz por vez: entrar numa chamada privada sai do canal de voz do servidor, e o
  contrário também.

## Pontos de atenção

- **Sinalização.** Tocar, aceitar e recusar são eventos novos no WebSocket. A sala do LiveKit é
  criada para a conversa, e o token de voz só sai para os dois participantes.
- **Estado de voz.** O webhook do LiveKit hoje vira `VOICE_STATE_UPDATE` de um canal de servidor; a
  chamada privada precisa de um estado próprio, que não aparece em nenhum servidor.
- **Chamada com o app fechado ou minimizado.** Fechado, não toca (não há processo rodando).
  Minimizado, uma notificação do Windows e um som. Decidir se o app fica na bandeja do sistema ao
  fechar a janela.
- **Duas pessoas ligando uma para a outra ao mesmo tempo.** Resolver no servidor (as duas chamadas
  viram uma só).
- **Reaproveitar o `voice.rs`.** A chamada é a mesma `Call` de hoje, com outra sala. O chiado curto
  ao desmutar (issue 04 de `desktop-ajustes`) aparece aqui também.
- **Custo.** Minutos do LiveKit Cloud contam igual aos de servidor.
- **Web congelada.** A web não toca nem atende.

## Possíveis impossibilidades

Tocar com o app fechado não dá sem um processo em segundo plano. Fora disso, nenhuma.

## Muda o que já existe

Entrar num canal de voz de servidor passa a encerrar uma chamada privada aberta, e vice-versa.

## Plano de testes

Automatizados:

- Integração no servidor: só os dois participantes recebem o token da sala; um terceiro recebe
  404; recusar e cancelar encerram a chamada para os dois; ligações cruzadas viram uma só.
- `core`: a máquina de estados da chamada (tocando, em chamada, encerrada, sem resposta), com
  testes de cada transição e do tempo limite.

Funcional (`scripts/teste-chamada-privada.ps1`, duas máquinas ou duas contas): ligar e aceitar;
falar e ouvir; mudo e PTT funcionando; recusar; cancelar antes de atender; não atender e ver a
chamada desistir; entrar num canal de voz durante a chamada privada e ver a privada encerrar;
derrubar a rede de um lado e ver o outro saber que a chamada caiu.

Regressão: a comum, com atenção a `teste-desktop-voz.ps1`, `teste-desktop-ptt.ps1` e
`teste-voz-token.ps1`: os canais de voz de servidor continuam iguais, inclusive com a web.
