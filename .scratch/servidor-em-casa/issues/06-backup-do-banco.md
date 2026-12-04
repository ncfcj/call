# Backup diário do banco, com teste de restauração

Status: needs-triage
Tipo: script (`scripts/backup-banco.ps1`) e tarefa agendada no PC
Blocked by: 03

## O que fazer

- `scripts/backup-banco.ps1`:
  - `pg_dump --format=custom` do banco `call` para a pasta de backup (outro disco), nome com a data;
  - mantém 7 diários e 4 semanais e apaga o resto;
  - sai com erro se o dump falhar ou ficar vazio;
  - opcional: avisa o monitor por um ping de sucesso (issue 07).
- A senha do banco vem do `pgpass.conf` da conta da tarefa, não da linha de comando.
- Registrar a tarefa no Agendador (diária, de madrugada, mesmo sem login), documentada no `LEIA.md`.
- A cópia fora de casa e a cifra seguem a decisão 6 da spec.
- `-Restaurar <arquivo>`: restaura num banco `call_teste` e mostra as contagens. É o teste mensal.

## Como conferir

- Rodar a tarefa à mão gera o arquivo; rodar oito vezes com datas simuladas mantém só os da regra.
- Restaurar o dump em `call_teste` dá as mesmas contagens que o banco `call`.
