# Backup diário do banco, fora do disco do WSL, com teste de restauração

Status: ready-for-human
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

## Comments

### Feito (04/12/2026)

- `deploy/wsl/backup.sh`: `pg_dump --format=custom` para `call-AAAA-MM-DD.dump` na pasta do
  `~/call-env/backup.env`. Grava num `.parcial`, confere com o `pg_restore --list` e só então
  renomeia: um dump que falha não apaga nada. Mantém os 7 mais novos e, das semanas anteriores às
  deles, o mais novo de cada uma de 4. Escreve "backup concluído" e chama o
  `CALL_BACKUP_PING_URL`, se houver (um ping que falha só avisa).
- `backup.sh --restaurar <arquivo>`: restaura no `call_teste`, mostra as contagens das tabelas do
  `call` e do `call_teste` lado a lado e apaga o `call_teste`.
- `call-backup.service` e `call-backup.timer` (4h, `RandomizedDelaySec=15min`, `Persistent=true`),
  instalados pelo `deploy/wsl/instalar-backup.sh [pasta]`, que também faz o primeiro backup.
- `deploy/wsl/LEIA.md`, seção 4: a pasta, ligar, conferir, o teste mensal, a cópia fora de casa
  cifrada com o 7-Zip e como voltar um backup no Call de verdade.
- `scripts/teste-backup.sh`, no Ubuntu do WSL: "Tudo certo", 26 conferências, incluindo 36 dias
  simulados para a retenção e os comandos da seção 4.6.
- Falta, com o dono: escolher o disco (este PC só tem o `C:`), rodar o `instalar-backup.sh` (pede
  o `sudo`) e decidir a cópia fora de casa (decisão 6 da spec).

### Decisões do dono (05/12/2026)

- Os backups ficam no PC, e o dono tira cópias à mão de tempo em tempo (decisão 6). Para onde vão
  essas cópias segue aberto.
