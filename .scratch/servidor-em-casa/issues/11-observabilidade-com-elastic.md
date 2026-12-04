# Observabilidade e monitoramento com o Elastic

Status: needs-triage
Tipo: configuração no git (`deploy/windows/elastic/`, sem segredos) e execução pelo dono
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
  - `LOG_FORMAT=json` no `.env` do serviço; o log do WinSW em `C:\Call\logs`;
  - o Elastic Agent como serviço do Windows, inscrito numa política do Fleet. O token de inscrição
    fica com o dono, fora do git e do chat;
  - um papel `call_monitor` no Postgres, com `pg_monitor` e nada mais, com a senha guardada só na
    política do Agent.
- **Integrações na política:**
  - *Custom Logs* (ou *Filestream*) para `C:\Call\logs\*.log`, com o parser de JSON;
  - *PostgreSQL:* os logs e as métricas;
  - *System:* CPU, memória, disco e rede;
  - *Windows:* o estado dos serviços do Call, do Postgres e do `cloudflared`.
- **Synthetics (Uptime):** um monitor HTTP em `https://call.<domínio>/health`, a cada minuto, de um
  local do Elastic. Espera o status 200 e `"database":true`.
- **Regras de alerta no Kibana**, por e-mail para o dono:
  - o `/health` fora do ar por 5 minutos;
  - mais de N linhas `ERROR` em 10 minutos (N definido no ensaio);
  - disco acima de 85%;
  - nenhuma linha de "backup concluído" em 26 h (o `backup-banco.ps1` da issue 06 escreve essa
    linha);
  - um dos três serviços parado.
- **Painel no Kibana:**
  - requisições por status;
  - latência do `tower_http`;
  - conexões WebSocket abertas, se o log mostrar;
  - erros recentes;
  - CPU, memória e disco;
  - o tamanho do banco.
- **Retenção:** uma política de ciclo de vida nos índices com o prazo da decisão 9 (proposta:
  30 dias, o mesmo das mensagens).
- **No git, em `deploy/windows/elastic/`, sem nenhum segredo:**
  - a política do Agent exportada;
  - as regras;
  - o painel (export do Kibana);
  - um `LEIA.md` com a instalação.
- **Se o Sentry sair (decisão 4):** tirar o `SENTRY_DSN` do `.env`, sem mudar o código.

## Fora do escopo

- Traces e APM: pedem o OpenTelemetry no servidor, ou seja, código e uma dependência nova. Reabrir
  se os logs não bastarem.
- Monitorar o LiveKit Cloud: ele tem o painel próprio.

## Como conferir

- No Kibana, as linhas do call-server aparecem com nível, alvo e campos separados, e uma busca
  por `level: ERROR` funciona.
- Parar o serviço do call-server:
  - o Synthetics marca o `/health` como fora em até 2 minutos;
  - o alerta chega por e-mail;
  - subir de novo encerra o alerta.
- Um backup forçado a falhar dispara o alerta de backup no dia seguinte (ou com o prazo da regra
  encurtado no teste).
- O painel mostra CPU, memória, disco, os três serviços e o tamanho do banco.
- Nenhum segredo nos arquivos de `deploy/windows/elastic/` (conferir antes do commit).
