# O compose de produção: banco e call-server, com atualização e rollback

Status: needs-triage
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
  - `WEB_ORIGIN=https://call.<domínio>` e `CLIENT_IP_HEADER=cf-connecting-ip`.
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
