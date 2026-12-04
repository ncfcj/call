# Backup diário do banco, fora do disco do WSL, com teste de restauração

Status: needs-triage
Tipo: script (`deploy/wsl/backup.sh`) e timer do systemd no Ubuntu
Blocked by: 04

## O que fazer

- `deploy/wsl/backup.sh`:
  - `docker compose exec -T db pg_dump -U postgres --format=custom call` para
    `/mnt/d/call-backups/` (ou o disco escolhido), com a data no nome;
  - mantém 7 diários e 4 semanais e apaga o resto;
  - sai com erro se o dump falhar ou ficar vazio, e escreve uma linha "backup concluído" no
    journal;
  - opcional: o ping de sucesso do monitor (issue 07).
- `deploy/wsl/call-backup.service` e `call-backup.timer` (diário, de madrugada, `Persistent=true`),
  instalados pelo `LEIA.md`.
- A cópia fora de casa e a cifra seguem a decisão 6 da spec.
- `backup.sh --restaurar <arquivo>`: restaura num banco `call_teste` do mesmo contêiner e mostra as
  contagens. É o teste mensal.

## Como conferir

- `systemctl start call-backup` gera o arquivo no disco do Windows; oito execuções com datas
  simuladas mantêm só os da regra.
- Restaurar o dump em `call_teste` dá as mesmas contagens que o banco `call`.
- `systemctl list-timers` mostra o próximo backup.
