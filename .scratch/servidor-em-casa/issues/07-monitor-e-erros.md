# Monitor do /health e destino dos erros

Status: wontfix (descartada pelo Nilton em 26/12/2026)
Prioridade: nenhuma (38; era alta) — o servidor roda no PC de casa e hoje ninguém avisa se ele cair; falta só escolher o serviço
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
