# Governança dos servidores: cargos e moderação

Status: needs-triage
Depende de: nada. Entra antes da `chamada-de-video` ou junto: remover da chamada vale para voz e
vídeo, que usam a mesma sala do LiveKit.

## Objetivo

Cada servidor tem três cargos, e só os cargos escolhidos moderam:

- **Dono:** um por servidor, o de hoje (`guilds.owner_id`). Pode tudo. Nunca é alvo de moderação.
- **Moderador:** nomeado e destituído pelo dono. Faz só as ações de moderação que o dono ligou
  para os moderadores daquele servidor.
- **Membro:** o cargo de todo mundo que entra. Não modera.

Ações de moderação:

- **Expulsar do servidor:** a pessoa deixa de ser membro na hora. Pode voltar com um convite novo.
- **Timeout por tempo determinado:** 5 min, 1 h, 1 dia ou 1 semana. Durante o timeout, a pessoa
  continua lendo, mas não manda mensagens e não entra na voz. Acaba sozinho no fim do prazo, e o
  dono ou um moderador pode tirar antes.
- **Remover da chamada:** tira a pessoa da sala de voz (e de vídeo, quando existir). Ela pode
  entrar de novo, a não ser que esteja de timeout.
- **Restringir um canal de texto:** num canal, impede um cargo (moderador ou membro) ou uma
  pessoa de **escrever** ou de **modificar** mensagens. As duas restrições são independentes.
  Ler continua liberado: canal oculto fica fora desta fase.
  - **Escrever:** enviar mensagens naquele canal.
  - **Modificar:** editar e apagar as próprias mensagens. Hoje o app não edita nem apaga
    mensagens, então esta restrição só passa a ter efeito quando essa função existir (spec
    própria, ainda não escrita). A regra e a checagem já nascem aqui, para a edição usar.
  - Vale a soma: se o cargo ou a própria pessoa estiver restrita, ela não pode. O dono nunca é
    restringido.

## Permissões estritas

- O servidor confere tudo. O client só esconde o que a pessoa não pode fazer, e não é ele que
  protege.
- **Interruptores do servidor**, que só o dono muda:
  - "moderadores podem expulsar";
  - "moderadores podem dar timeout";
  - "moderadores podem remover da chamada";
  - "moderadores podem restringir canais".
  
  Todos começam desligados: um moderador novo não faz nada até o dono ligar.
- **Hierarquia:**
  - o dono age sobre moderadores e membros;
  - um moderador age só sobre membros, nunca sobre outro moderador nem sobre o dono;
  - ninguém age sobre si mesmo.
  - **Nas restrições de canal:** o dono restringe o cargo de moderador, o de membro e qualquer
    pessoa que não seja ele. Um moderador restringe só o cargo de membro e membros específicos.
- **Mudar cargos:** só o dono nomeia e destitui moderadores. Transferir o servidor para outro
  dono fica fora desta fase.
- Quem perde o cargo de moderador perde as permissões na próxima requisição, sem esperar login.

## Escopo inicial

- **Servidor:**
  - `guild_members.role` (`member` ou `moderator`; o dono continua em `guilds.owner_id`);
  - `guild_members.timeout_until` (nulo quando não há timeout);
  - os quatro interruptores, como colunas em `guilds`;
  - `channel_restrictions`: canal, alvo (um cargo ou um usuário), `deny_send` e `deny_modify`, com
    uma linha por alvo e por canal;
  - um registro das ações (quem, o quê, em quem, quando, até quando), só para o dono e os
    moderadores consultarem depois. Não há tela para ele nesta fase.
- **Rotas:**
  - `PUT /guilds/{id}/members/{user}/role`;
  - `PATCH /guilds/{id}/moderation`, para os interruptores;
  - `DELETE /guilds/{id}/members/{user}`, para expulsar;
  - `PUT` e `DELETE /guilds/{id}/members/{user}/timeout`;
  - `DELETE /channels/{id}/voice/participants/{user}`, para remover da chamada;
  - `GET` e `PUT /channels/{id}/restrictions`, para ver e trocar a lista inteira de restrições do
    canal. Quem pode ver é quem pode mudar.
- **O que cada um pode no canal:** `GET /guilds/{id}/channels` devolve, para quem pede, se ele
  pode escrever e modificar em cada canal de texto. Assim o client não precisa conhecer a lista
  de restrições.
- **Checagem num lugar só:** o `GuildAccess` de `server/src/access.rs` ganha o cargo do usuário e
  uma função `can(acao, alvo)`, usada por todas as rotas. Ela substitui o `require_owner` onde
  couber.
- **Efeito na hora:**
  - **Expulsão:** o `Hub` tira as conexões da pessoa daquele servidor, e ela recebe um evento para
    o app tirar o servidor da lista. Os outros membros recebem `GUILD_MEMBER_REMOVE`. Se ela
    estiver na voz, sai também.
  - **Timeout:** `POST /channels/{id}/messages` e `POST /channels/{id}/voice/token` recusam com um
    erro que diz até quando vai o timeout. Se a pessoa estiver na voz, sai. O prazo é só uma
    comparação com o relógio, sem tarefa agendada.
  - **Remover da chamada:** `RemoveParticipant` na API do LiveKit (`livekit-api`, já é
    dependência), e o `VoiceStates` atualiza pelo webhook, como hoje.
  - **Restrição de canal:** `POST /channels/{id}/messages` recusa quem não pode escrever (403, com
    a mensagem "Você não pode escrever neste canal"). O "digitando" também não é difundido para
    essa pessoa naquele canal.
- **Proto:**
  - `Member` ganha `role` e `timeout_until`;
  - `Channel` ganha `can_send` e `can_modify`, calculados para quem pede;
  - eventos novos `GUILD_MEMBER_UPDATE` (cargo e timeout), `GUILD_MEMBER_REMOVE` e
    `CHANNEL_PERMISSIONS_UPDATE` (só o id do canal; o client pede os canais de novo).
- **Desktop:**
  - menu do botão direito no nome, na lista de membros, com as ações que a pessoa pode fazer;
  - na voz, o mesmo menu ganha "Remover da chamada", ao lado do volume;
  - confirmação antes de expulsar;
  - o timeout pede o prazo;
  - um selo de cargo na lista de membros;
  - aba "Moderação" nas Configurações do servidor, só para o dono, com os interruptores e os
    moderadores;
  - no canal de texto, um item "Restrições" no menu do canal, para quem pode mudar: marcar
    "escrever" e "modificar" por cargo e por pessoa;
  - quem não pode escrever vê a caixa de mensagem desligada, com "Você não pode escrever neste
    canal".
- **Web, congelada:** só não quebra. Ela ignora os campos novos e trata o `GUILD_MEMBER_REMOVE`
  como hoje trata a saída.

## Fora do escopo

- Banimento (impedir de voltar por convite).
- Cargos personalizados e cores de cargo.
- Permissões por canal além de escrever e modificar: canal oculto, só leitura de histórico e
  canal de voz restrito.
- Restrição com prazo: uma restrição de canal fica até alguém tirar. Para um prazo, use o timeout.
- Editar e apagar mensagens em si (spec própria).
- Transferir o servidor para outro dono.
- Silenciar alguém na voz sem tirar da chamada.
- Apagar mensagens de outros.
- Tela do registro de moderação.
- Motivo obrigatório na ação.

## Pontos de atenção

- **Corrida na voz:** o token do LiveKit vale alguns minutos. Quem foi expulso ou levou timeout
  com um token já emitido poderia entrar de novo antes de ele vencer. O servidor remove na hora e
  também recusa no webhook `participant_joined`: quem entra sem poder é removido de novo.
- **Dono imune:** nenhuma rota aceita o dono como alvo, nem do próprio dono.
- **Último estado vence:** duas ações ao mesmo tempo sobre a mesma pessoa (por exemplo, dois
  moderadores) resolvem pelo banco, com `UPDATE ... WHERE` e conferindo as linhas afetadas, sem
  ler antes e gravar depois.
- **Relógio:** o timeout usa o `now()` do Postgres, não o relógio do client.
- **Conexões abertas:** a expulsão precisa fechar também a inscrição no WebSocket. Senão a pessoa
  continua recebendo as mensagens até reconectar.
- **Restrição e cargo:** uma pessoa promovida a moderadora sai das restrições do cargo de membro e
  entra nas do cargo de moderador. As restrições dela como pessoa continuam. O teste cobre essa
  troca.
- **Mensagem que chegou antes:** restringir não apaga o que a pessoa já escreveu. A restrição vale
  da próxima requisição em diante.

## Muda o que já existe

- `GuildAccess::require_owner` passa a ser um caso de `can`. Os testes de "só o dono" continuam,
  com os mesmos resultados.
- `GET /guilds/{id}/members` devolve `role` e `timeout_until`. `is_owner` fica, para a web
  congelada.
- O token de voz e o envio de mensagem ganham a recusa por timeout.

## Plano de testes

- **Matriz de permissões, em `server/tests/`:** cada combinação de quem age (dono, moderador com
  o interruptor ligado, moderador com ele desligado, membro, alguém de fora) × ação × alvo (dono,
  moderador, membro, a própria pessoa). Cada caso responde o código certo: 204, 403 ou 404 para
  quem não é membro, sem revelar se o servidor existe.
- **Mudança de cargo:** destituir um moderador tira o poder dele na requisição seguinte, e um
  moderador não consegue se promover nem promover outro.
- **Expulsão:**
  - a pessoa some da lista;
  - o WebSocket dela para de receber mensagens daquele servidor;
  - ela não acessa mais canais nem histórico (403 ou 404);
  - um convite novo a traz de volta como membro, sem o cargo antigo.
- **Timeout:**
  - mensagem e token de voz são recusados até o prazo;
  - com o prazo vencido (teste com o horário do banco adiantado), volta a funcionar;
  - tirar antes do prazo funciona;
  - quem estava na voz sai.
- **Remover da chamada:** a chamada ao LiveKit sai com o canal e a identidade certos (com o
  cliente do LiveKit de mentira nos testes), e o webhook de entrada de quem não pode é removido.
- **Restrição de canal:**
  - membro com o cargo restrito, membro restrito como pessoa e moderador com o cargo restrito
    recebem 403 ao escrever; o dono nunca;
  - o mesmo membro escreve normalmente noutro canal;
  - um moderador não consegue restringir o cargo de moderador, outro moderador nem o dono;
  - `can_send` e `can_modify` em `GET /guilds/{id}/channels` batem com a recusa real;
  - promover e destituir troca as restrições de cargo que valem para a pessoa;
  - a checagem de "modificar" tem testes de unidade, mesmo sem rota que a use ainda.
- **Eventos:** `GUILD_MEMBER_UPDATE`, `GUILD_MEMBER_REMOVE` e `CHANNEL_PERMISSIONS_UPDATE` chegam
  aos membros do servidor e a mais ninguém.
- **Desktop:**
  - teste de unidade do menu: só aparecem as ações que o cargo e os interruptores permitem;
  - um script em `scripts/`, com três contas (dono, moderador, membro), passa pela matriz na mão:
    expulsar, timeout (no prazo curto), remover da chamada e ligar e desligar os interruptores.

## Issues (a quebrar depois da triagem)

1. Servidor: cargos, interruptores, `can` no `GuildAccess` e a rota de mudar cargo, com a matriz
   de permissões.
2. Servidor: expulsar, com o efeito no `Hub`, na voz e nos eventos.
3. Servidor: timeout e remover da chamada, com o LiveKit e a recusa no webhook.
4. Servidor: restrições de canal (escrever e modificar), `can_send` e `can_modify` nos canais,
   com os testes.
5. Desktop: menus, selo de cargo, confirmação, escolha do prazo e a aba Moderação.
6. Desktop: a tela de restrições do canal e a caixa de mensagem desligada.
