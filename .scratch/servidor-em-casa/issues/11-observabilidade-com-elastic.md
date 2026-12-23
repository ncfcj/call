# Observabilidade e monitoramento com o Elastic

Status: needs-triage
Prioridade: baixa (39; nem urgente nem importante) — o monitor da 07 cobre o essencial; anda junto do item 27 (métricas)
Tipo: configuração no git (`deploy/wsl/elastic/`, sem segredos) e execução pelo dono
Blocked by: 04, 05, 06
Não bloqueia a virada (issue 10): pode entrar depois, com o monitor da issue 07 cobrindo até lá.

## O que fazer

- **Decisão 9 da spec:** Elastic Cloud (recomendado) ou Elasticsearch e Kibana no PC. No PC, o
  monitor externo da issue 07 continua obrigatório.
- **Conferir os logs antes de mandá-los para fora:** nenhuma linha com senha, token, ticket do
  WebSocket ou cookie. O `server/src/trace.rs` já registra só o padrão da rota, e não a URL; a
  conferência é numa amostra real de um dia de log, e o que aparecer vira uma issue própria antes
  de ligar o envio.
- **No PC:**
  - a imagem já usa `LOG_FORMAT=json`, e o Docker guarda os logs de cada contêiner;
  - o Elastic Agent como mais um contêiner do compose (num `profile` próprio, `elastic`), inscrito
    numa política do Fleet, com os logs do Docker e o socket do Docker montados. Montar o socket,
    mesmo como `:ro`, dá ao Agent o controle do Docker: só a imagem oficial, com a versão fixada.
    O token de inscrição fica com o dono, fora do git e do chat;
  - um papel `call_monitor` no Postgres, com `pg_monitor` e nada mais, com a senha guardada só na
    política do Agent.
- **Integrações na política:**
  - *Docker:* os logs dos contêineres (o do `server` com o parser de JSON) e o estado, a CPU e a
    memória de cada um;
  - *PostgreSQL:* os logs e as métricas;
  - *System:* CPU, memória, disco e rede da VM do WSL.
- **Synthetics (Uptime):** um monitor HTTP em `https://callserver.com.br/health`, a cada minuto, de um
  local do Elastic. Espera o status 200 e `"database":true`.
- **Regras de alerta no Kibana**, por e-mail para o dono:
  - o `/health` fora do ar por 5 minutos;
  - mais de N linhas `ERROR` em 10 minutos (N definido no ensaio);
  - disco acima de 85%;
  - nenhuma linha de "backup concluído" em 26 h (o `backup.sh` da issue 06 escreve essa
    linha);
  - um contêiner parado ou reiniciando em laço.
- **Painel no Kibana:**
  - requisições por status;
  - latência do `tower_http`;
  - conexões WebSocket abertas, se o log mostrar;
  - erros recentes;
  - CPU, memória e disco;
  - o tamanho do banco.
- **Retenção:** uma política de ciclo de vida nos índices com o prazo da decisão 9 (proposta:
  30 dias, o mesmo das mensagens).
- **No git, em `deploy/wsl/elastic/`, sem nenhum segredo:**
  - a política do Agent exportada;
  - as regras;
  - o painel (export do Kibana);
  - um `LEIA.md` com a instalação.
- **Se o Sentry sair (decisão 4):** tirar o `SENTRY_DSN` do `call.env`, sem mudar o código.

## Fora do escopo

- Traces e APM: pedem o OpenTelemetry no servidor, ou seja, código e uma dependência nova. Reabrir
  se os logs não bastarem.
- Monitorar o LiveKit Cloud: ele tem o painel próprio.

## Como conferir

- No Kibana, as linhas do call-server aparecem com nível, alvo e campos separados, e uma busca
  por `level: ERROR` funciona.
- `docker compose stop server`:
  - o Synthetics marca o `/health` como fora em até 2 minutos;
  - o alerta chega por e-mail;
  - subir de novo encerra o alerta.
- Um backup forçado a falhar dispara o alerta de backup no dia seguinte (ou com o prazo da regra
  encurtado no teste).
- O painel mostra CPU, memória, disco, os contêineres e o tamanho do banco.
- Nenhum segredo nos arquivos de `deploy/wsl/elastic/` (conferir antes do commit).

## Comments

### Decisões do dono (05/12/2026)

- No próprio PC, depois da virada (decisão 9). Ele passa a receber também os erros que iam para o
  Sentry. Conta para o teto de memória do `.wslconfig` (seção 2.4 do `LEIA.md`).
- A retenção dos logs segue aberta.

### Logs pelo Loki (23/12/2026)

- O dono pediu os logs no Loki, com prazo de 24 horas. O Loki e o Alloy entram no compose e aparecem
  no Grafana que já existe (`deploy/wsl/LEIA.md`, seção 7.7): a parte de logs desta issue não espera
  mais o Elastic, e a retenção dos logs fica decidida.
- Restam os alertas e as métricas do banco e do PC. Vale reavaliar se ainda pedem o Elastic, já que
  o Grafana e o Prometheus cobrem os dois.
