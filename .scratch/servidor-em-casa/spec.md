# Servidor em casa: o Call num PC com Windows 11

Status: needs-triage
Prioridade: a definir na triagem.
Depende de: nada no código. Pede um domínio próprio (decisão do dono, veja "Decisões").
Mexe com: `deploy/`, `render.yaml`, `server/src/config.rs` (o `SIGNUP_CODE`), `desktop/src/main.rs`
(o `DEFAULT_API_URL`), `api-gateway` (o túnel do Cloudflare cobre parte da opção B de lá).

## Objetivo

Tirar a API do Render, o banco do Neon e (se o dono quiser) os erros do Sentry, e rodar tudo num
PC secundário com Windows 11, sempre ligado. Migrar os dados do Neon numa virada planejada, com
rollback.

Pronto quando:

- a API e o WebSocket respondem em `https://<domínio do dono>`, servidos pelo PC;
- os dados do Neon estão no Postgres do PC, com as contagens conferidas;
- o app desktop publicado aponta para o domínio, e os apps instalados continuam logados;
- o PC volta sozinho depois de queda de energia e de reinício do Windows Update;
- há backup diário do banco, com uma restauração testada;
- o Render e o Neon ficaram parados por um prazo combinado e só então foram apagados.

## Como é hoje

- **Render** (grátis, Docker, Ohio): API e web na mesma origem, `https://call-70hr.onrender.com`. O
  Cloudflare do Render escreve o `cf-connecting-ip` (`CLIENT_IP_HEADER`).
- **Neon:** Postgres na mesma região. O pool tem 5 conexões (`server/src/main.rs`).
- **LiveKit Cloud:** a voz, fora do caminho da API.
- **Sentry:** ligado pelo `SENTRY_DSN`. Sem ele, o servidor roda igual.
- **App desktop:** `DEFAULT_API_URL` fixo no binário; `CALL_API_URL` troca em desenvolvimento.
  Atualiza sozinho pelas releases do GitHub, ao abrir e a cada 6 h.
- **`deploy/`:** pronto para uma VM Ubuntu (systemd, Caddy, `ufw`, `instalar.sh` com rollback do
  binário). Nada disso roda no Windows, mas a lógica do `instalar.sh` serve de modelo.

Fatos do código que a mudança precisa respeitar:

- `WEB_ORIGIN`, sem valor, cai no `RENDER_EXTERNAL_URL` e depois nas origens de desenvolvimento.
  No PC ele tem de ser definido.
- O `SIGNUP_CODE` só é obrigatório quando existe `RENDER_EXTERNAL_URL`. No PC, esquecer a variável
  **abre o cadastro**. Precisa mudar antes da virada (issue 02).
- O `client_ip` (`server/src/limit.rs`) aceita o `X-Forwarded-For` só de uma conexão do loopback, e
  com `CLIENT_IP_HEADER` aceita esse header de qualquer conexão. Por isso o servidor precisa escutar
  **só no loopback** (`BIND_ADDR=127.0.0.1:3000`, o padrão), seja qual for o proxy.
- O servidor lê um `.env` na pasta em que roda (`dotenvy`). Os segredos ficam nesse arquivo, no PC,
  com permissão só para o administrador e para a conta do serviço. Nunca no git nem no chat.
- O encerramento limpo é pelo Ctrl+C (`shutdown_signal`). No Windows não há SIGTERM: o serviço
  precisa parar o processo com Ctrl+C antes de matar.
- O app desktop salva o cookie de refresh e o devolve à URL atual (`restore_refresh_cookie`). Como
  os refresh tokens ficam no banco, quem estava logado continua logado depois da troca de URL,
  desde que a tabela venha junto na migração. Um `JWT_SECRET` novo só invalida os access tokens,
  que duram pouco.

## 1. Como o servidor roda no Windows

**Recomendação: tudo nativo, sem Docker.** O Docker Desktop no Windows depende do WSL2 e, por
padrão, só sobe depois do login de alguém; um serviço nativo sobe com a máquina.

- **Postgres:** o instalador oficial (EDB) do PostgreSQL 17, que já se instala como serviço
  automático. Ajustes:
  - `listen_addresses = 'localhost'` no `postgresql.conf` (o instalador põe `*`);
  - nenhuma regra de entrada no firewall para a 5432 (apagar a que o instalador criar);
  - um papel `call` dono do banco `call`, sem superusuário; a senha fica no `.env` do serviço;
  - a versão do `pg_dump` tem de ser igual ou maior que a do Neon (conferir com
    `SHOW server_version` antes de instalar).
- **call-server:** o `call-server.exe` compilado em release no PC de desenvolvimento
  (`cargo build --release -p call-server`, alvo MSVC). Vira serviço por um invólucro, porque o
  executável não fala a API de serviços do Windows:
  - **WinSW** (recomendado): um `.exe` e um XML no git, sem segredos. Sobe com o Windows
    (`Automatic (Delayed Start)`, depois do Postgres), reinicia se cair, para com Ctrl+C e roda numa
    conta sem privilégio. Guarda o stdout em arquivo com rotação por tamanho.
  - Alternativas: o NSSM (sem manutenção desde 2017) e o Shawl (Rust, pequeno, sem rotação de log).
  - Escrever o serviço no próprio servidor (crate `windows-service`) fica de fora: é código a mais
    para o que o invólucro já faz.
- **Pastas:**
  - `C:\Call\` com o executável, o XML do WinSW e o `.env`, este só para administradores e para a
    conta do serviço;
  - `C:\Call\logs\`;
  - `C:\Call\web\`, se o client web continuar no ar (veja "Decisões");
  - `D:\` ou outro disco para os backups.
- **Logs:** o stdout do servidor, em arquivo, com rotação do WinSW (por exemplo, 10 arquivos de
  10 MB). `RUST_LOG=call_server=info,tower_http=info`, como no Render. O `LOG_FORMAT=json` fica
  opcional: em arquivo local, o texto é mais fácil de ler.
- **Atualizações:** um `scripts/deploy-pc.ps1`, no lugar do `deploy.ps1`, que segue o
  `instalar.sh`:
  1. compila;
  2. copia o `.exe` para o PC (compartilhamento de rede ou OpenSSH, decisão do dono);
  3. guarda o binário atual como `call-server.antes.exe`;
  4. para o serviço, troca o binário e sobe de novo;
  5. espera o `/health` com `"database":true` por até 30 s;
  6. se não subir, volta o binário anterior e mostra o fim do log.

  O mesmo aviso de hoje vale: as migrations não voltam, então só mudanças compatíveis no banco.
- **O próprio Windows:**
  - energia sem suspensão e sem hibernação;
  - na BIOS, "ligar ao voltar a energia";
  - horário ativo do Windows Update cobrindo o uso, para o reinício cair de madrugada;
  - os serviços sobem sem ninguém logado, então não é preciso login automático;
  - um no-break, se houver, segura as quedas curtas.

## 2. Acesso pela internet com segurança

Requisitos, iguais para qualquer opção:

- HTTPS com certificado válido, renovado sozinho.
- O IP real de quem chama, num header que só o proxy escreve: o servidor escuta só no loopback, e
  nada além do proxy fala com ele.
- O WebSocket longo passa. O heartbeat do servidor é de 20 s, abaixo de qualquer limite de
  ociosidade das opções abaixo; uma queda do proxy vira uma reconexão do app (`Backoff`).
- `WEB_ORIGIN=https://<domínio>`, o CORS e o 403 para outras origens continuam como estão. O app
  desktop não manda `Origin`; o client web, se servido, fica na mesma origem.
- Nenhuma porta do PC aberta além do necessário.

| | A: Caddy + porta no roteador + DNS dinâmico | B: Cloudflare Tunnel (recomendado) |
| --- | --- | --- |
| Como funciona | O roteador encaminha 80 e 443 ao PC; o Caddy faz o TLS (Let's Encrypt) e o proxy para `127.0.0.1:3000`; um cliente de DNS dinâmico atualiza o IP | O `cloudflared`, como serviço, abre uma conexão de saída para o Cloudflare; o domínio aponta para o túnel |
| Portas abertas | 80 e 443 no roteador e no firewall do Windows | Nenhuma de entrada |
| CGNAT da operadora | **Não funciona** sem IPv4 público (comum em fibra doméstica no Brasil); confira o IP WAN do roteador | Funciona |
| IP de casa | Exposto no DNS | Escondido |
| IP real | `X-Forwarded-For` do Caddy, já aceito do loopback; sem `CLIENT_IP_HEADER` | `cf-connecting-ip`, que o Cloudflare sobrescreve; `CLIENT_IP_HEADER=cf-connecting-ip`, como hoje |
| DDoS e WAF | Nenhum: o tráfego bate direto no link de casa | Os do Cloudflare grátis, e regras de limite e de WAF (o que a opção B da spec `api-gateway` avalia) |
| WebSocket | Sem limite de ociosidade no Caddy | Suportado; o Cloudflare corta após 100 s ociosos, e o heartbeat de 20 s evita |
| Domínio | Qualquer um, ou um subdomínio grátis do DNS dinâmico (DuckDNS) | Um domínio próprio com o DNS no Cloudflare (cerca de R$ 40 a 70 por ano) |
| Quando o IP muda | Fica fora do ar até o DNS dinâmico atualizar (minutos) | Nada muda |
| Configuração no git | O Caddyfile de hoje, com ajustes | O `config.yml` do túnel, sem a credencial |

**Recomendação: B, o Cloudflare Tunnel**, com o domínio próprio no Cloudflare. Ele resolve o CGNAT,
não abre porta e não expõe o IP de casa. Também dá, de graça, parte da proteção que a spec
`api-gateway` pesa. O custo é depender do Cloudflare: se ele cair, o Call cai, como já acontece hoje
pelo Render.

Detalhes da opção B:

- O `cloudflared` como serviço do Windows (`cloudflared service install`), com um túnel nomeado. A
  credencial do túnel fica no PC, fora do git.
- A regra de entrada `call.<domínio>` vai para `http://127.0.0.1:3000`. Uma regra final
  `http_status:404` recusa outros nomes.
- **O header só o proxy escreve:** com o servidor escutando só no loopback, só processos do próprio
  PC chegam a ele, e o único que deve fazê-lo é o `cloudflared`.
- **Firewall do Windows:** nenhuma regra de entrada nova. Conferir que não há regra liberando 3000
  ou 5432. O perfil de rede "Pública" é o mais fechado e basta; "Privada" só se o deploy for pelo
  compartilhamento de rede (decisão 7).
- **Sem domínio próprio:** o Tailscale Funnel dá HTTPS num nome `*.ts.net`, sem porta aberta. Mas o
  nome fica preso ao Tailscale, e trocar depois exige uma release do app. Fica como plano C.
- **Administração remota do PC:** o Tailscale ou a Área de Trabalho Remota só pela rede local.
  Nunca a 3389 aberta no roteador.

## 3. LiveKit: fica no LiveKit Cloud

| | LiveKit Cloud (recomendado) | LiveKit no PC |
| --- | --- | --- |
| Rede | Nada a abrir em casa | Mídia em UDP (uma faixa, por exemplo 50000 a 60000), 7881/TCP e um TURN em 443/TLS num nome próprio, tudo encaminhado no roteador |
| Túnel | Não se aplica | O Cloudflare Tunnel não leva a mídia WebRTC em UDP: exige a opção A no mínimo para a voz, e o CGNAT a impede |
| Banda | A do LiveKit | A de **subida** de casa: o SFU reenvia cada fluxo para cada ouvinte; vídeo e tela compartilhada pesam muito |
| Qualidade | Servidores perto de cada pessoa | Tudo passa pela casa do dono |
| Custo | O plano grátis atual | Zero em dinheiro; mais um serviço para manter e atualizar |

A voz já está fora do caminho da API. Mudá-la não ajuda a sair do Render e do Neon, e traz o
problema de rede mais difícil. **Fica onde está**: `LIVEKIT_URL` e as chaves vão iguais para o
`.env` do PC. Reabrir se o plano grátis do LiveKit acabar ou se o uso passar dele.

## 4. O que fica no lugar do Sentry

O servidor já roda sem `SENTRY_DSN`, sem mudar código. Opções:

- **Manter o Sentry** (grátis): é só copiar o DSN para o `.env` do PC. Perde-se apenas o commit na
  versão, que vinha do `RENDER_GIT_COMMIT` e cai no nome do pacote.
- **Sair do Sentry:** os erros ficam no log em arquivo, e falta um aviso. Duas formas:
  - um monitor externo grátis no `/health` (UptimeRobot ou Healthchecks.io), que avisa por e-mail quando o PC cai;
  - uma olhada no log quando alguém reclamar.
- **GlitchTip no PC** (compatível com o SDK do Sentry): fica de fora. Precisa de Docker e de outro
  banco, para um grupo de amigos.

**Recomendação:** o monitor externo no `/health` vale nas duas opções, porque é o único aviso de
que o PC caiu (o Sentry roda dentro do processo que caiu). Manter o Sentry ou não é do dono.

### Observabilidade com o Elastic (issue 11)

O dono quer o Elastic para logs, métricas, monitoramento e alertas. Ele entra depois da virada, sem
bloqueá-la, e sem mudar o código do servidor:

- **Logs:** `LOG_FORMAT=json` no `.env`. O servidor já escreve um JSON por linha (`tracing`),
  com nível, alvo e campos, e o WinSW guarda isso em `C:\Call\logs`. O Elastic Agent, como serviço
  do Windows, lê esses arquivos e os do Postgres e manda tudo para o Elasticsearch.
- **Métricas:** pelas integrações prontas do Agent:
  - *System:* CPU, memória, disco e rede do PC;
  - *Windows:* os serviços do Call, do Postgres e do `cloudflared`;
  - *PostgreSQL:* conexões, tamanho do banco e consultas lentas, com um papel `pg_monitor` só de
    leitura.
- **Monitoramento de fora:** o Synthetics (Uptime) do Elastic Cloud testa
  `https://call.<domínio>/health` de fora da casa. Precisa rodar fora do PC: um monitor no próprio
  PC não avisa quando o PC cai.
- **Erros:** as linhas `ERROR` no Kibana, com uma regra de alerta (por e-mail). Cobrem o principal
  do Sentry, sem o agrupamento por erro nem a pilha. Com isso o Sentry pode sair (decisão 4).
- **Alertas:** regras do Kibana para:
  - o `/health` fora do ar por mais de 5 minutos;
  - erros acima de um limiar;
  - disco acima de 85%;
  - backup sem sucesso há mais de 26 h (o `backup-banco.ps1` escreve uma linha de log ao terminar);
  - um serviço do Windows parado.
- **Traces (APM):** ficam de fora. Pediriam o OpenTelemetry no servidor (camada OTLP no `tracing`),
  ou seja, código e uma dependência nova. Reabrir se os logs não bastarem para achar lentidão.

Onde o Elastic roda é decisão do dono:

| | Elastic Cloud (recomendado) | Elasticsearch e Kibana no próprio PC |
| --- | --- | --- |
| Quando o PC cai | O Synthetics e os alertas continuam e avisam | Cai junto: ninguém é avisado |
| Recursos do PC | Só o Elastic Agent | Elasticsearch pede vários GB de RAM, além do Postgres e do Call |
| Custo | Pago depois do período de teste (conferir o preço na página do Elastic) | Zero em dinheiro; mais dois serviços para manter, atualizar e guardar |
| Rede | Saída HTTPS do Agent; nada aberto | O Kibana só pelo Tailscale ou pela rede local, nunca na internet |

No PC, o Elastic só serve com um monitor de fora (UptimeRobot ou Healthchecks.io) para cobrir a
queda. Os segredos do Elastic (o token de inscrição do Agent e as chaves de API) ficam no PC e com o
dono, fora do git e do chat. O log de requisição já registra só o padrão da rota, e não a URL,
justamente porque ela traz o ticket do WebSocket e o código do convite (`server/src/trace.rs`).
Mesmo assim, conferir uma amostra antes de ligar o envio. Os logs levam ids de usuário, de servidor
e de canal: a retenção no Elastic segue a das mensagens (30 dias, proposta).

## 5. Backups e o que acontece quando o PC cai

- **Backup diário:** um `scripts/backup-banco.ps1` roda pelo Agendador de Tarefas, de madrugada,
  com uma conta de serviço. Ele faz:
  - `pg_dump --format=custom` para outro disco, com o nome da data;
  - mantém 7 diários e 4 semanais;
  - grava o resultado no log, e uma falha aparece no monitor (por exemplo, o ping de sucesso do
    Healthchecks.io).
- **Cópia fora de casa:** o dump tem mensagens e hashes de senha. Se for para a nuvem (OneDrive ou
  parecido), vai cifrado (7-Zip com AES e senha guardada pelo dono, ou `age`). Decisão do dono.
- **Teste de restauração:** uma vez por mês, ou a cada mudança no script, restaurar o último dump
  num banco `call_teste` e conferir as contagens. O mesmo script da migração (issue 09) serve.
- **O que se perde:** no máximo um dia, se o disco morrer. Menos que isso pede arquivamento de WAL;
  fica de fora até alguém precisar.
- **PC desligado, sem energia ou sem internet:** o Call fica fora do ar inteiro, sem failover. O
  app mostra a reconexão e volta sozinho. A voz em andamento continua no LiveKit, mas ninguém novo
  consegue entrar, porque o token vem da API. O monitor avisa o dono.
- **Disco ou PC perdido de vez:** reinstalar seguindo `deploy/windows/LEIA.md`, restaurar o último
  dump e reabrir o túnel. O mesmo túnel pode rodar em outra máquina com a credencial guardada pelo
  dono. Medir esse tempo uma vez, no ensaio.

## 6. A virada

**A ideia principal: trocar o endereço do app antes de trocar o servidor.** Se a release que muda o
`DEFAULT_API_URL` sair junto com a virada, os apps que ainda não se atualizaram batem no Render
congelado, e o rollback exige outra release. Por isso, em duas fases:

**Fase 1, dias antes, sem risco:**

1. O domínio no Cloudflare (issue 01).
2. `call.<domínio>` como domínio próprio do serviço no Render, com um CNAME **sem proxy** (nuvem
   cinza: o Cloudflare na frente do Cloudflare do Render dá problema) e TTL de 60 s.
3. No Render, `WEB_ORIGIN` com as duas origens, a do Render e a nova.
4. Uma release do app com `DEFAULT_API_URL = "https://call.<domínio>"` (issue 08). Os apps se
   atualizam ao abrir, ao longo dos dias, ainda falando com o Render.
5. O PC pronto em paralelo (issues 03 a 07), com o túnel testado num nome de ensaio
   (`teste.<domínio>`) e um banco vindo de um dump de ensaio (issue 09).

**Fase 2, a virada, numa janela avisada aos amigos:**

1. **Congelar a escrita:** suspender o serviço no Render, pelo painel, feito pelo dono (o MCP do
   Render é só leitura). A partir daqui, nada escreve no Neon.
2. **`pg_dump` do Neon:**
   - pela conexão **direta**, não pelo pooler, com `sslmode=require`;
   - `--format=custom --no-owner --no-privileges`, porque os papéis do Neon não existem no PC;
   - a URL vem de uma variável de ambiente do terminal do dono, nunca do chat nem do git.
3. **`pg_restore`** no banco `call`, vazio, com `--no-owner --no-privileges --role=call`. A tabela
   `_sqlx_migrations` vem junto, e o servidor não reaplica nada.
4. **Conferir as contagens:** `count(*)` de cada tabela de `public`, nos dois bancos, e a última
   versão em `_sqlx_migrations`. Qualquer diferença para a virada.
5. **Subir o call-server no PC**, conferir o `/health` pelo túnel e fazer um login de teste.
6. **Trocar a URL:** apontar `call.<domínio>` para o túnel (`cloudflared tunnel route dns`, que
   troca o CNAME para `<id>.cfargotunnel.com`, com proxy). Sai o domínio próprio do Render.
7. **O app desktop:** nada a fazer, já aponta para o domínio. Quem estava logado continua logado,
   porque os refresh tokens vieram no dump.
8. **Os apps velhos** (sem a release da fase 1) ainda apontam para `call-70hr.onrender.com`, que
   está suspenso. Eles se atualizam na próxima abertura, porque a atualização vem do GitHub e não
   da API.

**Rollback:**

- **Antes de qualquer escrita no PC:** voltar o CNAME para o Render, reativar o serviço lá e
  pronto. O Neon não mudou desde o congelamento.
- **Depois de escritas no PC:** congelar o PC (parar o serviço), fazer o `pg_dump` do PC e o
  `pg_restore` no Neon (com `--clean`, num branch novo do Neon por segurança), e então o mesmo
  caminho. Por isso a janela tem um ponto de decisão: a virada fica, ou volta antes de liberar o
  uso.
- O Render suspenso e o Neon intactos ficam **14 dias** (proposta) antes de serem apagados. Depois
  disso, o rollback é restaurar um backup do PC num lugar novo.

**Depois da virada:**

- `render.yaml` e o `deploy.ps1` da VM: apagar, ou deixar com um aviso, conforme a decisão do dono.
- `README.md` e `Plano de MVP.md` com o novo endereço e o novo deploy.
- A spec `api-gateway` atualizada: o Cloudflare na frente passou a existir.

## Decisões do dono

1. **Domínio:** comprar um (e qual), ou ficar sem domínio com o Tailscale Funnel ou o DuckDNS.
   A recomendação, um domínio no Cloudflare, é a base do resto.
2. **Túnel ou porta aberta:** recomendado o Cloudflare Tunnel. Conferir antes se o roteador tem
   IPv4 público, caso a escolha seja a porta aberta.
3. **LiveKit:** recomendado ficar no LiveKit Cloud.
4. **Sentry:** manter (grátis) ou sair. O monitor externo no `/health` entra nos dois casos. Com
   o Elastic (issue 11), os erros vão para o Kibana, e o Sentry pode sair.
5. **O client web:** continuar servindo no PC (precisa do `trunk` no Windows para compilar) ou
   aposentar. Ele está congelado, e aposentar diminui o que fica exposto.
6. **Backups fora de casa:** para onde, e quem guarda a senha da cifra.
7. **Como o deploy chega ao PC:** compartilhamento de rede ou OpenSSH do Windows.
8. **Prazo** até apagar o Render e o Neon (proposta: 14 dias) e a **data da janela**.
9. **Elastic:** no Elastic Cloud (recomendado, pago depois do teste) ou no próprio PC; e a
   retenção dos logs.

## Fora do escopo

- Alta disponibilidade, segundo servidor ou réplica do banco.
- Arquivamento contínuo de WAL (perda menor que um dia).
- Mover o LiveKit.
- Limites compartilhados entre instâncias (continua uma instância).

## Riscos

- **Energia e internet de casa:** o Call fica fora do ar com elas. O monitor avisa, mas não resolve.
- **Windows Update:** reinicia o PC. Com os serviços automáticos ele volta, mas fica alguns minutos
  fora do ar.
- **Dependência do Cloudflare:** a mesma de hoje, trocada de lugar.
- **Disco único:** sem o backup fora de casa, um disco perdido leva os dados.
- **Migrations:** continuam só para frente; o rollback do binário não desfaz o banco.
