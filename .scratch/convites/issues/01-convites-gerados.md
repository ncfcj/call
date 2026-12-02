# Convites gerados pelo dono e pelos moderadores, de uso único ou com prazo

Status: ready-for-human
Depende de: governança 07 (aba e diálogos do servidor)

## O que fazer

- **Servidor:**
  - migration com a tabela `guild_invites`;
  - `POST /guilds/{id}/invites` (dono e moderadores; 403 para membro; 422 para `max_uses` fora de
    1 a 100);
  - `POST /invites/{code}` aceita também os convites gerados, conta a entrada na mesma transação
    e responde 404 para convite vencido, esgotado ou inexistente.
- **Proto e api-client:** `CreateInviteRequest`, `InviteDuration`, `Invite` e
  `ApiClient::create_invite`.
- **Desktop:**
  - botão **Convite** na barra de canais, só para o dono e os moderadores, no lugar do código
    fixo;
  - diálogo com **Uso único** ou **Com prazo** (prazo e entradas), **Gerar convite** e
    **Copiar**.

## Como conferir

- Testes de integração em `server/tests/invites.rs`.
- Script `scripts/teste-desktop-convites.ps1`.

## Comments

- Feito no mesmo PR da governança 07 (ncfcj/call#44), a pedido, dentro da v0.8.0.
- Uso único é `{ expires_in: "7d", max_uses: 1 }`: vence em 7 dias se ninguém usar.
- "Com prazo": 30 minutos, 1 hora, 1 dia ou 7 dias, e 1, 5, 10, 25, 50, 100 entradas ou sem
  limite. O servidor aceita qualquer número de 1 a 100.
- Todo moderador gera convites, sem interruptor do dono (a spec pede só dono e moderadores).
- A barra de canais não mostra mais o código fixo; ele continua valendo no servidor (issue 02).
  Os scripts de teste antigos que mandavam copiar o convite agora mandam gerar um "Com prazo,
  sem limite".
- Mudar uma opção no diálogo apaga o código gerado da tela, para não copiar um convite que não
  bate com o que está marcado.
- `POST /invites/{code}` trava a linha do convite (`FOR UPDATE`): no teste, duas entradas ao
  mesmo tempo num convite de uso único deixam entrar só uma.
- Conferido à mão contra um servidor local: 403 para membro, 422 para 0 entradas, uso único
  esgota na segunda pessoa, quem já é membro não gasta, sem limite e código fixo funcionam.
- Script: `scripts/teste-desktop-convites.ps1`.
