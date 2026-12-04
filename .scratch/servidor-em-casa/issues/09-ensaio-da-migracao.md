# Script da migração do Neon e o ensaio

Status: needs-triage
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
  teste apontado para ele, pelo `teste.<domínio>`, e faz login com a própria conta.

## Como conferir

- O ensaio termina com as contagens iguais (as escritas durante o ensaio podem gerar diferença de
  poucas linhas, que o script mostra).
- O login com a conta real funciona no servidor de ensaio.
- O tempo total fica anotado na issue 10.
