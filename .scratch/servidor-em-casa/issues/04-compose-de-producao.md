# O compose de produção: banco e call-server, com atualização e rollback

Status: ready-for-human
Tipo: código e scripts (`deploy/wsl/`); execução pelo dono no PC
Blocked by: 02, 03

## O que fazer

- `deploy/wsl/compose.yaml`:
  - `db`: `postgres:17`, volume `pgdata`, nenhuma porta publicada, `healthcheck` com `pg_isready`,
    `restart: unless-stopped`;
  - `deploy/wsl/initdb/01-papel-call.sh`, montado em `/docker-entrypoint-initdb.d`: cria o papel
    `call` sem superusuário, com a senha vinda do `call.env`, dono do banco `call`. O superusuário
    `postgres` fica só para administrar;
  - `server`: construído do `deploy/Dockerfile`, `env_file: ~/call-env/call.env`,
    `BIND_ADDR=0.0.0.0:3000`, porta só em `127.0.0.1:3000`, `depends_on` o `db` saudável,
    `restart: unless-stopped`;
  - logs com `json-file`, `max-size: 10m` e `max-file: 10`, nos dois.
- `deploy/wsl/call.env.example`, no modelo do `deploy/call.env.example`:
  - `PREENCHA` nos segredos: senhas do banco, chaves do LiveKit, `SIGNUP_CODE`, `TUNNEL_TOKEN`;
  - `DATABASE_URL=postgres://call:<senha>@db:5432/call`;
  - `WEB_ORIGIN=https://callserver.com.br` e `CLIENT_IP_HEADER=cf-connecting-ip`.
- `deploy/wsl/instalar.sh`, rodado uma vez no Ubuntu:
  - cria `~/call-env/call.env` a partir do exemplo, com `chmod 600` e um `JWT_SECRET` gerado;
  - recusa seguir se ainda houver `PREENCHA`;
  - sobe o compose e espera o `/health` com `"database":true`.
- `deploy/wsl/atualizar.sh`, no espírito do `instalar.sh` da VM:
  - `git pull`, guarda a imagem atual como `call-server:anterior`, `build` e `up -d server`;
  - espera o `/health` por 60 s;
  - sem saúde, volta a `call-server:anterior` e mostra o fim do log.
- Teste local, em `scripts/teste-compose-producao.ps1` (no Docker desta máquina, com um
  `call.env` de teste sem segredos reais):
  - sobe, confere o `/health`;
  - confere que o `db` não tem porta publicada e que o papel `call` não é superusuário;
  - um `atualizar.sh` com uma imagem quebrada volta para a anterior;
  - um `docker compose restart` volta sozinho.

## Como conferir

- No PC, depois de reiniciar sem login, `curl http://127.0.0.1:3000/health` no Ubuntu responde
  `"database":true`.
- Da rede de casa, nem a 3000 nem a 5432 respondem no IP do PC.
- O `call.env` tem permissão `600` e não está no repositório.

## Comments

### Em andamento (04/12/2026)

- Escritos: `deploy/wsl/compose.yaml`, `initdb/01-papel-call.sh`, `call.env.example`, `comum.sh`,
  `instalar.sh`, `atualizar.sh`, a seção 3 do `LEIA.md` e `scripts/teste-compose-producao.sh`.
- Mudanças em relação ao "O que fazer": as senhas do banco ficam num `db.env` à parte, geradas pelo
  `instalar.sh` (o call-server não recebe a senha do superusuário); o `TUNNEL_TOKEN` fica para a
  issue 05; o teste é em bash, para rodar no Ubuntu do próprio PC servidor.
- **Ainda não testado de ponta a ponta.** Na nuvem, o build da imagem não alcança o apt de dentro do
  contêiner (rede da sessão). Próximo passo: rodar `bash scripts/teste-compose-producao.sh` no
  Ubuntu do PC servidor e corrigir o que falhar.

### Testado no PC (04/12/2026)

- `bash scripts/teste-compose-producao.sh` no Ubuntu 24.04 do WSL (Docker 29.10, Compose 5.8):
  "Tudo certo", as 21 conferências, e a cópia de teste apagada no fim.
- A primeira rodada falhou no build: os estágios `server` e `web` do `deploy/Dockerfile` compilam
  ao mesmo tempo e descompactavam o mesmo crate no cache do registry ("File exists"). Corrigido com
  `sharing=locked` no registry e um cache de `target` para cada estágio.
- Falta, com o dono: o `instalar.sh` de verdade com os segredos reais, o reinício sem login e a
  conferência da 3000 e da 5432 a partir da rede de casa.

### Decisões do dono (05/12/2026)

- A instalação ficou automática: o `instalar.sh` pergunta o domínio e os valores do `call.env`
  (os segredos sem eco; `Enter` no `SIGNUP_CODE` gera um). Testado no `scripts/teste-instalar.sh`.
- A conferência depois de reiniciar sem login é o `scripts\conferir-call-pc.ps1`, no Windows.
- Sem Sentry (decisão 4): o `SENTRY_DSN` saiu do `call.env.example`.
