# Monitor do /health e destino dos erros

Status: ready-for-human
Prioridade: alta (38; urgente e importante) — o servidor roda no PC de casa e hoje ninguém avisa se ele cair
Tipo: configuração (painéis externos) e documentação
Blocked by: 05

## O que fazer

- Um monitor externo grátis em `https://callserver.com.br/health` (a escolha do serviço é do dono),
  com alerta por e-mail quando ficar fora por mais de 5 minutos.
- O ping de sucesso do backup (issue 06), se o serviço escolhido tiver.
- Sentry, conforme a decisão 4:
  - manter: o dono copia o DSN para o `call.env` do PC;
  - sair: nada no código; documentar no `LEIA.md` onde estão os logs.

## Como conferir

- `docker compose stop server` gera o alerta; subir de novo o encerra.
- Com o Sentry mantido, um erro forçado em ambiente de teste aparece no projeto.

## Comments

### Decisões do dono (05/12/2026)

- Sem Sentry (decisão 4): os erros ficam no `docker compose logs` até o Elastic (issue 11).
- Falta o dono escolher o monitor externo do `/health` e onde cai o ping do backup.

### O serviço escolhido (09/12/2026)

O dono pediu o serviço gratuito com o melhor plano grátis. Os dois candidatos são grátis; o
escolhido é o **Better Stack**:

| | Better Stack (Free) | UptimeRobot (Free) |
| --- | --- | --- |
| Monitores | 10, somando monitores e heartbeats | 50 |
| Checagem | a cada 3 min | a cada 5 min |
| Palavra-chave na resposta | sim | sim |
| Heartbeat (o ping do backup) | sim | não no grátis |
| Alertas | e-mail e Slack | e-mail (outras integrações limitadas) |
| Uso | "para projetos pessoais" | os textos divergem entre pessoal e comercial |

Para o Call, que precisa de um monitor e um heartbeat, a checagem mais curta e o heartbeat pesam
mais do que os 50 monitores. Números das páginas de preço em dezembro de 2026; confira ao criar a
conta.

### Entregue no PR (09/12/2026)

- O `/health` confere também o LiveKit (item 14 da backlog): `"livekit":true|false`, e o
  `"status"` só é `"ok"` com o banco e a voz de pé.
- O passo a passo do monitor e do heartbeat do backup em `deploy/wsl/LEIA.md`, seção 7.
- Falta o dono: criar a conta, o monitor e o heartbeat (seção 7) e fazer o teste de parar o
  `server`.
