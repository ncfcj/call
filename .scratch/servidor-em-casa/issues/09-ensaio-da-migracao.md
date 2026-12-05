# Script da migração do Neon e o ensaio

Status: ready-for-human
Tipo: script (`deploy/wsl/migrar-banco.sh`) e ensaio pelo dono, sem congelar nada
Blocked by: 04

## O que fazer

- `deploy/wsl/migrar-banco.sh`, rodado no Ubuntu do PC:
  - lê a URL de origem da variável `ORIGEM_URL` do terminal (o dono a define com `read -s`); nunca
    de argumento, do git ou do chat;
  - `pg_dump --format=custom --no-owner --no-privileges` num contêiner `postgres:17` descartável,
    pela conexão direta do Neon (`sslmode=require`), para um arquivo em `/mnt/d/call-backups/`;
  - com o `server` parado, recusa restaurar num banco que já tenha tabelas, a menos que
    `--substituir`;
  - `pg_restore --no-owner --no-privileges --role=call` no contêiner `db`;
  - compara `count(*)` de cada tabela de `public` e a última versão de `_sqlx_migrations` nos dois
    bancos e sai com erro se algo diferir;
  - mostra o tempo de cada passo, para dimensionar a janela.
- O mesmo script serve ao rollback (origem: o banco do PC; destino: um branch novo do Neon).
- O ensaio: com o Render no ar, o dono restaura num banco `call_ensaio`, sobe um call-server de
  teste apontado para ele, pelo `teste.callserver.com.br`, e faz login com a própria conta.

## Como conferir

- O ensaio termina com as contagens iguais (as escritas durante o ensaio podem gerar diferença de
  poucas linhas, que o script mostra).
- O login com a conta real funciona no servidor de ensaio.
- O tempo total fica anotado na issue 10.

## Comments

### Feito (05/12/2026)

- `deploy/wsl/migrar-banco.sh`: a URL vem da `ORIGEM_URL` (ou da `DESTINO_URL`, na volta), lida com
  `read -rs`, e só chega ao contêiner pelo ambiente, nunca por argumento. `pg_dump --format=custom
  --no-owner --no-privileges` num `postgres:17` descartável (`sslmode=require` se a URL não disser
  outro), com o dump na pasta dos backups; `pg_restore --role=call`; a contagem de cada tabela e a
  migration mais recente comparadas, saindo com erro se diferirem; o tempo de cada passo.
- Recusa um banco do PC com tabelas sem `--substituir`, e o banco `call` com o `server` no ar.
- `--volta` é o rollback, para um banco remoto que precisa estar vazio (não aceita
  `--substituir`). `--so-comparar` só compara.
- `deploy/wsl/LEIA.md`, seção 5: antes, o ensaio (com um call-server de ensaio em `127.0.0.1:3001`
  ligado ao `call_ensaio`), a virada e a volta.
- `scripts/teste-migracao.sh`, no Ubuntu do WSL: "Tudo certo", 24 conferências, com um Postgres no
  papel do Neon (senha com `@` na URL, que não aparece na saída).
- Falta, com o dono: o ensaio com o Neon de verdade (o `pg_dump` pela internet e o tamanho real) e
  o login pelo `teste.callserver.com.br`, que depende do túnel (issue 05). Os tempos vão para a issue 10.

### Decisões do dono (05/12/2026)

- Sem ensaio (decisão 8): o `migrar-banco.sh` roda direto na virada (issue 10), com
  `--substituir`. O teste com o app atual e a `CALL_API_URL`, no passo 4 da virada, faz o papel do
  login no ensaio. A seção 5.2 do `LEIA.md` fica como opção, se um dia valer medir o tempo antes.
