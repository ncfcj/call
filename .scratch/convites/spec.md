# Convites com uso e prazo limitados

Status: ready-for-agent
Prioridade: média (13) — falta listar e revogar convites e limpar os vencidos (a issue 02 tem prioridade própria)
Depende de: governança (cargos de dono e moderador).

## Objetivo

Hoje cada servidor tem um código de convite fixo (`guilds.invite_code`) que qualquer membro vê e
repassa, e que vale para sempre. Esta feature troca isso por convites gerados na hora, que só o
dono e os moderadores geram, e que acabam sozinhos.

Dois tipos de convite:

- **Uso único:** entra uma pessoa e o convite acaba. Se ninguém usar, vence em 7 dias.
- **Com prazo:** vale por 30 minutos, 1 hora, 1 dia ou 7 dias, e para N entradas (de 1 a 100) ou
  sem limite de entradas. Acaba no que vier primeiro: o prazo ou a última entrada.

## Permissões

- **Gerar:** só o dono e os moderadores do servidor. Não há interruptor do dono para isso: todo
  moderador gera convites. O servidor confere; o app só esconde o botão.
- **Usar:** qualquer pessoa com conta. Quem já é membro e usa o convite não gasta uma entrada.
- Um convite vencido, esgotado ou inexistente responde igual (404), sem dizer qual dos três.

## Escopo inicial

- **Servidor:**
  - tabela `guild_invites`: código, servidor, quem gerou, quando, `expires_at` (sempre definido),
    `max_uses` (nulo é sem limite) e `uses`;
  - `POST /guilds/{id}/invites` com `{ expires_in: "30m" | "1h" | "1d" | "7d", max_uses: 1..100 | null }`,
    que devolve o convite (`code`, `guild_id`, `expires_at`, `max_uses`, `uses`). Uso único é
    `{ expires_in: "7d", max_uses: 1 }`;
  - `POST /invites/{code}` aceita o código fixo (como hoje) ou um convite gerado. A entrada e a
    contagem da entrada acontecem na mesma transação, com o convite travado (`FOR UPDATE`): dois
    pedidos ao mesmo tempo num convite de uso único deixam entrar só um.
- **Desktop:**
  - a barra de canais deixa de mostrar o código fixo. No lugar, o dono e os moderadores veem um
    botão **Convite**;
  - o botão abre um diálogo para escolher **Uso único** ou **Com prazo** (o prazo e o número de
    entradas), com o botão **Gerar convite**;
  - o convite gerado aparece no diálogo, com o prazo e as entradas, e um botão **Copiar** (com o
    aviso verde de copiado).

## Fora desta fase

- Aposentar o código fixo: o servidor continua aceitando, porque o app web (congelado) e as
  versões antigas do desktop ainda o mostram. Enquanto ele existir, um membro comum que tenha o
  código fixo ainda convida gente. Ver a issue 02.
- Listar e revogar os convites gerados.
- Apagar do banco os convites vencidos (são poucas linhas; um `DELETE` periódico resolve depois).

## Como conferir

- Testes de integração do servidor: só o dono e moderadores geram (403 para membro), validação
  de `max_uses`, uso único deixa entrar uma pessoa só, convite com N entradas para na N-ésima,
  convite vencido dá 404, quem já é membro não gasta entrada, o código fixo continua valendo.
- Script `scripts/teste-desktop-convites.ps1`: gerar os dois tipos no app e usar com robôs.
