# Script da migração do Neon e o ensaio

Status: needs-triage
Tipo: script (`scripts/migrar-banco.ps1`) e ensaio pelo dono, sem congelar nada
Blocked by: 03

## O que fazer

- `scripts/migrar-banco.ps1`:
  - lê a URL de origem de uma variável de ambiente do terminal (`ORIGEM_URL`); nunca de argumento,
    do git ou do chat;
  - lê o destino do `pgpass.conf` (banco `call` em `localhost`);
  - `pg_dump --format=custom --no-owner --no-privileges` pela conexão direta do Neon
    (`sslmode=require`) para um arquivo local;
  - recusa restaurar num banco que já tenha tabelas, a menos que `-Substituir`;
  - `pg_restore --no-owner --no-privileges --role=call`;
  - compara `count(*)` de cada tabela de `public` e a última versão de `_sqlx_migrations` nos dois
    bancos e sai com erro se algo diferir;
  - mostra o tempo de cada passo, para dimensionar a janela.
- O mesmo script serve ao rollback (origem: o PC; destino: um branch novo do Neon).
- O ensaio: o dono roda com o Render no ar num banco `call_ensaio`, sobe o call-server de teste nele,
  pelo túnel `teste.<domínio>`, e faz login com a própria conta.

## Como conferir

- O ensaio termina com as contagens iguais (as escritas durante o ensaio podem gerar diferença de
  poucas linhas, que o script mostra).
- O login com a conta real funciona no servidor de ensaio.
- O tempo total fica anotado na issue 10.
