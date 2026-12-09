# Servidor em casa: o Call num PC com Windows 11

Status: needs-triage
Prioridade: alta (38) para a issue 07, o monitor; baixa (39) para a 11, o Elastic. O resto foi entregue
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
  com `CLIENT_IP_HEADER` aceita esse header de qualquer conexão. Por isso **só o proxy pode alcançar
  o servidor**. No Docker, isso quer dizer: o call-server sem porta aberta para fora da rede do
  compose, e o `cloudflared` como o único outro contêiner nessa rede, além do banco.
- O `deploy/Dockerfile` já gera a imagem de produção, a mesma do Render: o call-server e o client
  web, rodando como `nobody`, com `LOG_FORMAT=json`. No Linux, o servidor encerra com calma no
  SIGTERM do `docker stop`.
- Os segredos ficam num `call.env` dentro do WSL, lido pelo compose (`env_file`), com permissão só
  para o dono (`chmod 600`). Nunca no git nem no chat.
- O app desktop salva o cookie de refresh e o devolve à URL atual (`restore_refresh_cookie`). Como
  os refresh tokens ficam no banco, quem estava logado continua logado depois da troca de URL,
  desde que a tabela venha junto na migração. Um `JWT_SECRET` novo só invalida os access tokens,
  que duram pouco.

## 1. Como o servidor roda: Docker no WSL

**Decisão do dono: tudo em contêineres, num Ubuntu do WSL2.** Um `compose.yaml` sobe o banco, a
API e o túnel juntos, com o mesmo comando em qualquer máquina, e a imagem é a mesma do Render.

### O WSL e o Docker

- **WSL2 com Ubuntu 24.04** (`wsl --install -d Ubuntu-24.04`), com o **systemd ligado** no
  `/etc/wsl.conf` (`[boot]` `systemd=true`).
- **Docker Engine instalado dentro do Ubuntu** (o pacote `docker-ce` do repositório oficial), e
  **não o Docker Desktop**:
  - o Docker Desktop só sobe depois que alguém faz login no Windows, e após um reinício do Windows
    Update o Call ficaria fora do ar até alguém entrar;
  - o Engine é um serviço do systemd do Ubuntu e sobe junto com o WSL.
- **O WSL subir sem login:** por padrão, o WSL só liga quando alguém o abre, e desliga a distro
  quando nada do Windows está usando. Duas peças resolvem:
  - uma tarefa do Agendador, "Ao iniciar o sistema", com a conta do dono e "Executar estando o
    usuário conectado ou não", que roda `wsl.exe -d Ubuntu-24.04 --exec sleep infinity`. Ela liga
    a distro (o systemd sobe o Docker, e o Docker sobe os contêineres) e a mantém ligada. A senha
    do Windows do dono fica guardada pelo Agendador, digitada por ele;
  - no `%UserProfile%\.wslconfig`, `vmIdleTimeout=-1` e um teto de memória (`memory=`, por exemplo
    4 GB sem o Elastic local).

  Isso **precisa ser validado** no PC (reiniciar sem login e ver o `/health` responder). É o ponto
  mais frágil do plano.
- **Os dados ficam no disco virtual do WSL** (`ext4.vhdx`). Um `wsl --unregister` ou a reinstalação
  da distro **apaga o banco**. Por isso o backup vai para um disco do Windows (`/mnt/d/...`).

### O compose (`deploy/wsl/compose.yaml`)

| Serviço | Imagem | Detalhes |
| --- | --- | --- |
| `db` | `postgres:17` (a mesma do `docker-compose.yml` de desenvolvimento) | volume `pgdata`; **nenhuma porta publicada**; `healthcheck` com `pg_isready`; um script de `initdb` cria o papel `call` sem superusuário, dono do banco `call` (o `POSTGRES_USER` da imagem seria superusuário) |
| `server` | construída do `deploy/Dockerfile` (último estágio) | `BIND_ADDR=0.0.0.0:3000` dentro da rede do compose; porta publicada só em `127.0.0.1:3000` do WSL, para o `/health` dos scripts; `depends_on` o `db` saudável; `DATABASE_URL=postgres://call:<senha>@db:5432/call` |
| `cloudflared` | `cloudflare/cloudflared` | `tunnel run` com o token do túnel (seção 2) |

- **Todos com `restart: unless-stopped`.** O Docker os sobe de novo depois de um reinício.
- **Logs:** o driver `json-file` do Docker, com rotação (`max-size: 10m`, `max-file: 10`), lidos
  com `docker compose logs`. O servidor já escreve JSON.
- **A versão do Postgres** tem de ser igual ou maior que a do Neon, por causa do `pg_dump`
  (conferir no painel do Neon).
- **Pastas no Ubuntu:** o repositório em `~/call` (só leitura na prática), o `call.env` em
  `~/call-env/call.env`, fora do repositório, e os backups em `/mnt/d/call-backups` (ou outro disco
  do Windows).

### Atualizações

Um `deploy/wsl/atualizar.sh`, rodado no Ubuntu do PC, no lugar do `instalar.sh`:

1. `git pull` na branch `main` do repositório;
2. guarda a imagem atual como `call-server:anterior`;
3. `docker compose build server` e `docker compose up -d server`;
4. espera o `http://127.0.0.1:3000/health` com `"database":true` por até 60 s;
5. se não subir, volta a `call-server:anterior` e mostra o fim do `docker compose logs server`.

O mesmo aviso de hoje vale: as migrations não voltam, então só mudanças compatíveis no banco. A
compilação acontece no PC servidor (o `Dockerfile` usa cache do cargo): a primeira demora, as
seguintes, não. Construir a imagem no GitHub Actions e baixá-la do GHCR fica como alternativa
(decisão 7).

### O próprio Windows

- energia sem suspensão e sem hibernação;
- na BIOS, "ligar ao voltar a energia";
- horário ativo do Windows Update cobrindo o uso, para o reinício cair de madrugada;
- não é preciso login automático, por causa da tarefa do Agendador;
- um no-break, se houver, segura as quedas curtas.

## 2. Acesso pela internet com segurança

Requisitos, iguais para qualquer opção:

- HTTPS com certificado válido, renovado sozinho.
- O IP real de quem chama, num header que só o proxy escreve: nada além do proxy alcança o
  servidor.
- O WebSocket longo passa. O heartbeat do servidor é de 20 s, abaixo de qualquer limite de
  ociosidade das opções abaixo; uma queda do proxy vira uma reconexão do app (`Backoff`).
- `WEB_ORIGIN=https://callserver.com.br`, o CORS e o 403 para outras origens continuam como estão. O app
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
| Configuração no git | O Caddyfile de hoje, com ajustes | O serviço no `compose.yaml`; o token fica no `call.env` |

**Recomendação: B, o Cloudflare Tunnel**, com o domínio próprio no Cloudflare. Ele resolve o CGNAT,
não abre porta e não expõe o IP de casa. Também dá, de graça, parte da proteção que a spec
`api-gateway` pesa. O custo é depender do Cloudflare: se ele cair, o Call cai, como já acontece hoje
pelo Render.

Detalhes da opção B:

- O `cloudflared` como contêiner do compose, num túnel gerenciado pelo painel do Cloudflare (Zero
  Trust → Networks → Tunnels). O túnel é identificado por um token, que fica no `call.env` como
  `TUNNEL_TOKEN`, fora do git.
- No painel, o nome público `callserver.com.br` aponta para `http://server:3000`, o nome do serviço na
  rede do compose. Outros nomes recebem 404.
- **O header só o proxy escreve:** o call-server não tem porta aberta para a rede de casa (só
  `127.0.0.1` do WSL), e na rede do compose só o `cloudflared` fala HTTP com ele.
- **Firewall do Windows:** nenhuma regra de entrada nova. O WSL2, no modo de rede padrão (NAT), não
  expõe para a rede de casa o que escuta no `127.0.0.1` dele. Não ligar o modo de rede "mirrored"
  nem um `netsh portproxy` para o Call. O perfil de rede "Pública" é o mais fechado e basta.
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
`call.env` do PC. Reabrir se o plano grátis do LiveKit acabar ou se o uso passar dele.

> **Mudou em 05/12/2026 (decisão 3):** o dono quer o LiveKit no PC, como parte do compose. A
> virada acontece com o LiveKit Cloud, como acima; a troca vem depois, na issue 12, com os custos
> de rede da tabela (porta UDP no roteador, IP público, IP de casa visível).

## 4. O que fica no lugar do Sentry

O servidor já roda sem `SENTRY_DSN`, sem mudar código. Opções:

- **Manter o Sentry** (grátis): é só copiar o DSN para o `call.env` do PC. Perde-se apenas o commit na
  versão, que vinha do `RENDER_GIT_COMMIT` e cai no nome do pacote.
- **Sair do Sentry:** os erros ficam no log em arquivo, e falta um aviso. Duas formas:
  - um monitor externo grátis no `/health` (UptimeRobot ou Healthchecks.io), que avisa por e-mail quando o PC cai;
  - uma olhada no log quando alguém reclamar.
- **GlitchTip no PC** (compatível com o SDK do Sentry): fica de fora. São mais contêineres, outro banco e
  um Redis, para um grupo de amigos.

**Recomendação:** o monitor externo no `/health` vale nas duas opções, porque é o único aviso de
que o PC caiu (o Sentry roda dentro do processo que caiu). Manter o Sentry ou não é do dono.

### Observabilidade com o Elastic (issue 11)

O dono quer o Elastic para logs, métricas, monitoramento e alertas. Ele entra depois da virada, sem
bloqueá-la, e sem mudar o código do servidor:

- **Logs:** a imagem já usa `LOG_FORMAT=json`, e o servidor escreve um JSON por linha (`tracing`),
  com nível, alvo e campos. O Elastic Agent, como mais um contêiner do compose, lê os logs dos
  contêineres (os do call-server, do Postgres e do `cloudflared`) e manda tudo para o
  Elasticsearch.
- **Métricas:** pelas integrações prontas do Agent:
  - *Docker:* o estado, a CPU e a memória de cada contêiner;
  - *System:* CPU, memória e disco da VM do WSL (não do Windows inteiro);
  - *PostgreSQL:* conexões, tamanho do banco e consultas lentas, com um papel `pg_monitor` só de
    leitura.
- **Monitoramento de fora:** o Synthetics (Uptime) do Elastic Cloud testa
  `https://callserver.com.br/health` de fora da casa. Precisa rodar fora do PC: um monitor no próprio
  PC não avisa quando o PC cai.
- **Erros:** as linhas `ERROR` no Kibana, com uma regra de alerta (por e-mail). Cobrem o principal
  do Sentry, sem o agrupamento por erro nem a pilha. Com isso o Sentry pode sair (decisão 4).
- **Alertas:** regras do Kibana para:
  - o `/health` fora do ar por mais de 5 minutos;
  - erros acima de um limiar;
  - disco acima de 85%;
  - backup sem sucesso há mais de 26 h (o `backup.sh` escreve uma linha de log ao terminar);
  - um contêiner parado ou reiniciando em laço.
- **Traces (APM):** ficam de fora. Pediriam o OpenTelemetry no servidor (camada OTLP no `tracing`),
  ou seja, código e uma dependência nova. Reabrir se os logs não bastarem para achar lentidão.

Onde o Elastic roda é decisão do dono:

| | Elastic Cloud (recomendado) | Elasticsearch e Kibana no próprio PC |
| --- | --- | --- |
| Quando o PC cai | O Synthetics e os alertas continuam e avisam | Cai junto: ninguém é avisado |
| Recursos do PC | Só o contêiner do Elastic Agent | Elasticsearch e Kibana em contêineres pedem vários GB de RAM a mais no teto do WSL |
| Custo | Pago depois do período de teste (conferir o preço na página do Elastic) | Zero em dinheiro; mais dois serviços para manter, atualizar e guardar |
| Rede | Saída HTTPS do Agent; nada aberto | O Kibana só pelo Tailscale ou pela rede local, nunca na internet |

No PC, o Elastic só serve com um monitor de fora (UptimeRobot ou Healthchecks.io) para cobrir a
queda. Os segredos do Elastic (o token de inscrição do Agent e as chaves de API) ficam no PC e com o
dono, fora do git e do chat. O log de requisição já registra só o padrão da rota, e não a URL,
justamente porque ela traz o ticket do WebSocket e o código do convite (`server/src/trace.rs`).
Mesmo assim, conferir uma amostra antes de ligar o envio. Os logs levam ids de usuário, de servidor
e de canal: a retenção no Elastic segue a das mensagens (30 dias, proposta).

## 5. Backups e o que acontece quando o PC cai

- **Backup diário:** um `deploy/wsl/backup.sh` roda por um timer do systemd no Ubuntu, de
  madrugada. Ele faz:
  - `docker compose exec -T db pg_dump --format=custom` para um disco do Windows
    (`/mnt/d/call-backups`), fora do disco virtual do WSL, com o nome da data;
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
- **Disco ou PC perdido de vez:** em qualquer máquina com Docker, clonar o repositório, pôr o
  `call.env` (guardado pelo dono), restaurar o último dump e `docker compose up -d`. O túnel vai
  junto, porque é só o token. Medir esse tempo uma vez, no ensaio.
- **A distro do WSL perdida** (reinstalação, `wsl --unregister`): o mesmo caminho, no mesmo PC.

## 6. A virada

> **Mudou em 05/12/2026 (decisão 8):** o dono escolheu virar de uma vez, sem a fase 1 e sem o
> ensaio. O roteiro em vigor é o da issue 10. Em resumo:
> - a release com o domínio sai **durante** a virada, depois de o dono testar o PC com o app atual
>   apontado para o domínio (`CALL_API_URL`);
> - até a release, voltar é só reativar o Render;
> - os apps velhos se atualizam ao abrir, porque a atualização vem do GitHub.
>
> O texto abaixo fica como o plano original.

**A ideia principal: trocar o endereço do app antes de trocar o servidor.** Se a release que muda o
`DEFAULT_API_URL` sair junto com a virada, os apps que ainda não se atualizaram batem no Render
congelado, e o rollback exige outra release. Por isso, em duas fases:

**Fase 1, dias antes, sem risco:**

1. O domínio no Cloudflare (issue 01).
2. `callserver.com.br` como domínio próprio do serviço no Render, com um CNAME **sem proxy** (nuvem
   cinza: o Cloudflare na frente do Cloudflare do Render dá problema) e TTL de 60 s.
3. No Render, `WEB_ORIGIN` com as duas origens, a do Render e a nova.
4. Uma release do app com `DEFAULT_API_URL = "https://callserver.com.br"` (issue 08). Os apps se
   atualizam ao abrir, ao longo dos dias, ainda falando com o Render.
5. O PC pronto em paralelo (issues 03 a 07), com o túnel testado num nome de ensaio
   (`teste.callserver.com.br`) e um banco vindo de um dump de ensaio (issue 09).

**Fase 2, a virada, numa janela avisada aos amigos:**

1. **Congelar a escrita:** suspender o serviço no Render, pelo painel, feito pelo dono (o MCP do
   Render é só leitura). A partir daqui, nada escreve no Neon.
2. **`pg_dump` do Neon:**
   - pela conexão **direta**, não pelo pooler, com `sslmode=require`;
   - `--format=custom --no-owner --no-privileges`, porque os papéis do Neon não existem no PC;
   - a URL vem de uma variável de ambiente do terminal do dono, nunca do chat nem do git.
   O `pg_dump` roda num contêiner `postgres:17` descartável, então não precisa de nada instalado
   no Ubuntu.
3. **`pg_restore`** no banco `call` do contêiner `db`, vazio, com o call-server parado e
   `--no-owner --no-privileges --role=call`. A tabela `_sqlx_migrations` vem junto, e o servidor não
   reaplica nada.
4. **Conferir as contagens:** `count(*)` de cada tabela de `public`, nos dois bancos, e a última
   versão em `_sqlx_migrations`. Qualquer diferença para a virada.
5. **Subir o call-server** (`docker compose up -d`), conferir o `/health` pelo túnel e fazer um
   login de teste.
6. **Trocar a URL:** no painel do túnel, o nome público `callserver.com.br` (o Cloudflare troca o
   CNAME para o túnel, com proxy). Sai o domínio próprio do Render.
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

Respostas do dono em 05/12/2026 marcadas com **Decidido**.

1. **Domínio:** comprar um (e qual), ou ficar sem domínio com o Tailscale Funnel ou o DuckDNS.
   A recomendação, um domínio no Cloudflare, é a base do resto.
   **Decidido:** `callserver.com.br`, comprado no registro.br, com o DNS no Cloudflare. O Call
   usa o próprio domínio (sem subdomínio `call.`): `https://callserver.com.br`.
2. **Túnel ou porta aberta:** recomendado o Cloudflare Tunnel. Conferir antes se o roteador tem
   IPv4 público, caso a escolha seja a porta aberta.
   **Decidido:** o Cloudflare Tunnel, quando houver a conta do Cloudflare.
3. **LiveKit:** recomendado ficar no LiveKit Cloud.
   **Decidido:** o LiveKit no PC, como parte do compose, mas depois da virada (issue 12). A virada
   acontece com o LiveKit Cloud; trocar depois é só o `call.env`, sem release.
4. **Sentry:** manter (grátis) ou sair. O monitor externo no `/health` entra nos dois casos. Com
   o Elastic (issue 11), os erros vão para o Kibana, e o Sentry pode sair.
   **Decidido:** sair do Sentry. Os erros e os logs vão para o Elastic no PC (issue 11); até lá,
   ficam no `docker compose logs`.
5. **O client web:** continuar servindo no PC (a imagem do `Dockerfile` já o inclui) ou
   aposentar. Ele está congelado, e aposentar diminui o que fica exposto.
   **Decidido:** continua servido no PC por ora; a decisão fica para depois.
6. **Backups fora de casa:** para onde, e quem guarda a senha da cifra.
   **Decidido:** os backups ficam no PC, e o dono tira cópias à mão de tempo em tempo. Para onde
   vão as cópias ainda está aberto.
7. **Como a versão nova chega ao PC:** compilar no próprio PC com `git pull` (recomendado, sem
   nada novo) ou uma imagem pronta no GHCR, gerada pelo GitHub Actions (um workflow a mais, deploy
   mais rápido).
8. **Prazo** até apagar o Render e o Neon (proposta: 14 dias) e a **data da janela**.
   **Decidido:** virar o quanto antes, de uma vez (big bang), sem o ensaio da issue 09 nem a
   release antecipada da issue 08. O Render é abandonado na virada. O prazo para apagar o Neon
   segue aberto (proposta: 14 dias, como rede para a volta).
9. **Elastic:** no Elastic Cloud (recomendado, pago depois do teste) ou no próprio PC; e a
   retenção dos logs.
   **Decidido:** no próprio PC, depois da virada. A retenção segue aberta.
10. **Docker no WSL** (decidido): o Docker Engine dentro do Ubuntu, e não o Docker Desktop, para
    subir sem login.

## Fora do escopo

- Alta disponibilidade, segundo servidor ou réplica do banco.
- Arquivamento contínuo de WAL (perda menor que um dia).
- Mover o LiveKit.
- Limites compartilhados entre instâncias (continua uma instância).

## Riscos

- **Energia e internet de casa:** o Call fica fora do ar com elas. O monitor avisa, mas não resolve.
- **Windows Update:** reinicia o PC. Com a tarefa do Agendador ele volta, mas fica alguns minutos
  fora do ar.
- **O WSL sem login:** a tarefa que liga e segura a distro é o ponto mais frágil. Se ela falhar
  depois de uma atualização do WSL, o Call só volta quando alguém abrir o WSL. O monitor externo
  avisa.
- **O banco dentro do disco virtual do WSL:** reinstalar a distro apaga os dados. O backup fora
  dele é obrigatório desde o primeiro dia.
- **Dependência do Cloudflare:** a mesma de hoje, trocada de lugar.
- **Disco único:** sem o backup fora de casa, um disco perdido leva os dados.
- **Migrations:** continuam só para frente; o rollback do binário não desfaz o banco.
