# Mensagens privadas entre usuários

Status: needs-triage
Prioridade: alta (4) — funcionalidade básica de um chat; destrava a chamada privada e o vídeo privado
Depende de: nada (é a base da chamada privada)
Bloqueia: `chamada-privada`

## Objetivo

Duas pessoas conversam por texto fora de qualquer servidor, com o mesmo histórico, digitando e
tempo real dos canais de texto.

## Escopo inicial

- Conversa 1:1. Grupo privado (3 ou mais pessoas) fica para depois.
- Lista de conversas na barra lateral do app desktop, acima ou ao lado da lista de servidores.
- Abrir uma conversa a partir do nome de alguém num servidor em comum.
- Histórico paginado, envio, digitando e aviso de mensagem nova (contador na lista).

## Fora do escopo

Grupos privados, anexos, edição e exclusão de mensagens (ainda não existem nos canais), lista de
amigos.

## Pontos de atenção

- **Modelo de dados.** Hoje todo canal pertence a um servidor (guild). Duas saídas: canal com
  `guild_id` nulo e uma tabela de participantes, ou uma tabela própria de conversas. A primeira
  reaproveita `messages` e o `MessageLog` do `core`; decidir num ADR.
- **WebSocket.** A inscrição é por servidor (`SUBSCRIBE {guild_id}`). A conversa privada precisa de
  uma entrega por usuário, que cada conexão recebe sem se inscrever.
- **Quem pode mandar para quem.** Sem regra, qualquer um com o id de outra pessoa manda mensagem
  (spam e assédio). Proposta: só quem divide um servidor, com a opção de bloquear. Bloquear entra
  no escopo.
- **Privacidade e TTL.** A retenção de 30 dias vale igual. A Fase 7 (cifra em repouso ou E2EE) fica
  mais simples numa conversa 1:1 que num servidor; levar isso em conta no modelo.
- **Notificação com o app fechado.** Não existe: o app precisa estar aberto. Com ele minimizado,
  uma notificação do Windows (toast) é possível.
- **Web congelada.** A web não ganha a tela de conversas. A API serve as duas, mas só o desktop
  mostra.
- **Limite de frequência.** Envio e digitando entram no mesmo limite dos canais (a pendência
  "Eventos do WebSocket sem limite de frequência" do plano vale aqui também).

## Possíveis impossibilidades

Nenhuma técnica. O risco é de produto: moderação e abuso sem um dono de servidor para agir.

## Muda o que já existe

Nada nos canais de servidor. A barra lateral do desktop ganha uma área nova.

## Plano de testes

Automatizados:

- Integração no servidor (`server/tests/`): criar a conversa, mandar e ler o histórico; um terceiro
  usuário recebe 404 ao ler ou mandar; quem foi bloqueado não manda; o expurgo do TTL apaga as
  mensagens vencidas da conversa.
- WebSocket: a mensagem privada chega só às conexões dos dois participantes, e nunca a quem só
  divide um servidor com eles.
- `core`: contador de não lidas e ordem da lista de conversas.

Funcional (`scripts/teste-mensagens-privadas.ps1`): duas contas num servidor em comum; abrir a
conversa pelo nome; mandar dos dois lados; digitando aparece; fechar e abrir o app e o histórico
continua; bloquear e confirmar que a outra conta não consegue mais mandar.

Regressão: a comum (plano, "Funcionalidades documentadas"), com atenção a `teste-websocket.ps1` e
`teste-desktop-chat.ps1`: os canais de servidor continuam entregando só aos inscritos.
