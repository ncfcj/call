#!/bin/bash
# Testa o deploy/wsl/backup.sh num projeto à parte, sem tocar no Call de produção: só o banco (sem
# compilar a imagem), outro nome de projeto, segredos e pasta de backups falsos, tudo apagado no fim.
# Roda no Ubuntu do PC servidor (ou em qualquer Linux com Docker): bash scripts/teste-backup.sh
set -uo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
wsl=$raiz/deploy/wsl
tmp=$(mktemp -d)
export COMPOSE_PROJECT_NAME=call-teste-backup
export CALL_ENV_DIR=$tmp/env CALL_BACKUP_DIR=$tmp/backups
falhas=0
servidor_ping=

ok() { echo "  ok    $1"; }
falha() { echo "  FALHA $1"; falhas=$((falhas + 1)); }
confere() { if eval "$2"; then ok "$1"; else falha "$1"; fi; }
dc() { (cd "$wsl" && docker compose "$@"); }
backup() { "$wsl/backup.sh" "$@" 2>&1; }
dumps() { (cd "$CALL_BACKUP_DIR" && ls call-*.dump 2>/dev/null | tr '\n' ' '); }

limpa() {
    echo "Limpando o projeto de teste..."
    [[ -n $servidor_ping ]] && kill "$servidor_ping" 2>/dev/null
    dc down -v --remove-orphans >/dev/null 2>&1
    rm -rf "$tmp"
}
trap limpa EXIT

mkdir -p "$CALL_ENV_DIR" "$CALL_BACKUP_DIR"
printf 'POSTGRES_PASSWORD=teste-postgres\nCALL_DB_PASSWORD=teste-call\n' >"$CALL_ENV_DIR/db.env"
: >"$CALL_ENV_DIR/call.env"

echo "Subindo só o banco..."
if ! dc up -d --wait db >/dev/null 2>&1; then
    echo "O banco não subiu."
    dc logs db
    exit 1
fi
# Tabelas com contagens conhecidas, criadas pelo papel call, como as do call-server.
dc exec -T db psql -U call -d call -v ON_ERROR_STOP=1 -q -c "
    CREATE TABLE canais (id int);
    INSERT INTO canais SELECT generate_series(1, 3);
    CREATE TABLE mensagens (id int, texto text);
    INSERT INTO mensagens SELECT g, 'oi ' || g FROM generate_series(1, 5) g;" || exit 1

echo "1. o backup de hoje"
saida=$(backup)
rc=$?
hoje=$CALL_BACKUP_DIR/call-$(date +%F).dump
confere "termina bem" '[[ $rc -eq 0 ]]'
confere "escreve \"backup concluído\"" '[[ $saida == *"backup concluído"* ]]'
confere "o arquivo tem a data no nome e não está vazio" '[[ -s $hoje ]]'
confere "é um dump no formato custom" '[[ $(head -c 5 "$hoje") == PGDMP ]]'
confere "não sobra arquivo .parcial" '[[ -z $(compgen -G "$CALL_BACKUP_DIR/*.parcial") ]]'

echo "2. restaurar dá as mesmas contagens"
saida=$(backup --restaurar "$hoje")
rc=$?
confere "termina bem" '[[ $rc -eq 0 ]]'
confere "canais: 3 e 3" 'grep -Eq "^canais +3 +3$" <<<"$saida"'
confere "mensagens: 5 e 5" 'grep -Eq "^mensagens +5 +5$" <<<"$saida"'
confere "diz que as contagens são iguais" '[[ $saida == *"as contagens são iguais"* ]]'
confere "apaga o call_teste no fim" \
    '[[ $(dc exec -T db psql -U postgres -tAc "select count(*) from pg_database where datname = '"'call_teste'"'") == 0 ]]'
dc exec -T db psql -U call -d call -q -c "INSERT INTO mensagens VALUES (6, 'depois do backup')"
saida=$(backup --restaurar "$hoje")
confere "aponta a tabela que mudou depois do backup" 'grep -Eq "^mensagens +6 +5 +<- diferente$" <<<"$saida"'
saida=$(backup --restaurar "$tmp/nao-existe.dump")
confere "recusa um arquivo que não existe" '[[ $? -ne 0 ]]'

echo "3. retenção: 36 dias seguidos deixam 7 diários e 4 semanais"
rm -f "$CALL_BACKUP_DIR"/*
touch "$CALL_BACKUP_DIR/outro-arquivo.txt"
erros=0
# De segunda, 05/01/2026, a segunda, 09/02/2026.
for i in $(seq 0 35); do
    CALL_BACKUP_DATA=$(date -d "2026-01-05 + $i days" +%F) "$wsl/backup.sh" >/dev/null 2>&1 || erros=$((erros + 1))
done
confere "os 36 backups terminam bem" '[[ $erros -eq 0 ]]'
# Diários: 03/02 a 09/02. Semanais: o domingo de cada uma das 4 semanas anteriores.
esperado="call-2026-01-11.dump call-2026-01-18.dump call-2026-01-25.dump call-2026-02-01.dump \
call-2026-02-03.dump call-2026-02-04.dump call-2026-02-05.dump call-2026-02-06.dump \
call-2026-02-07.dump call-2026-02-08.dump call-2026-02-09.dump "
confere "ficam só os da regra" '[[ $(dumps) == "$esperado" ]]'
confere "um arquivo de outro nome fica intacto" '[[ -f $CALL_BACKUP_DIR/outro-arquivo.txt ]]'

echo "4. com o banco parado, o backup falha e não apaga nada"
dc stop db >/dev/null 2>&1
saida=$(CALL_BACKUP_DATA=2026-02-10 backup)
rc=$?
confere "sai com erro" '[[ $rc -ne 0 ]]'
confere "não cria o arquivo do dia nem um .parcial" \
    '[[ ! -e $CALL_BACKUP_DIR/call-2026-02-10.dump && -z $(compgen -G "$CALL_BACKUP_DIR/*.parcial") ]]'
confere "os backups antigos continuam lá" '[[ $(dumps) == "$esperado" ]]'
dc up -d --wait db >/dev/null 2>&1

echo "5. o ping do monitor"
mkdir -p "$tmp/www"
: >"$tmp/www/ping"
python3 -m http.server 3997 --bind 127.0.0.1 --directory "$tmp/www" >"$tmp/ping.log" 2>&1 &
servidor_ping=$!
sleep 1
saida=$(CALL_BACKUP_DATA=2026-02-10 CALL_BACKUP_PING_URL=http://127.0.0.1:3997/ping backup)
rc=$?
confere "com o ping, termina bem" '[[ $rc -eq 0 ]]'
confere "o monitor recebeu o ping" 'grep -q "GET /ping" "$tmp/ping.log"'
saida=$(CALL_BACKUP_DATA=2026-02-11 CALL_BACKUP_PING_URL=http://127.0.0.1:1/ping backup)
rc=$?
confere "com o monitor fora, o backup é feito e avisa" \
    '[[ $rc -eq 0 && -s $CALL_BACKUP_DIR/call-2026-02-11.dump && $saida == *"ping do monitor falhou"* ]]'

echo "6. voltar um backup no banco call, como na seção 4.6 do LEIA.md"
ultimo=$CALL_BACKUP_DIR/call-2026-02-11.dump
dc exec -T db psql -U call -d call -q -c "INSERT INTO canais VALUES (99)"
dc exec -T db psql -U postgres -q -c 'DROP DATABASE call' -c 'CREATE DATABASE call OWNER call' &&
    dc exec -T db pg_restore -U postgres -d call --no-owner --role=call --exit-on-error <"$ultimo"
rc=$?
confere "os comandos do guia terminam bem" '[[ $rc -eq 0 ]]'
q_contagens="select (select count(*) from canais) || ' ' || (select count(*) from mensagens)"
q_donos="select string_agg(distinct tableowner, ',') from pg_tables where schemaname = 'public'"
confere "as contagens voltam às do backup" \
    '[[ $(dc exec -T db psql -U call -d call -tAc "$q_contagens") == "3 6" ]]'
confere "as tabelas voltam com o papel call como dono" \
    '[[ $(dc exec -T db psql -U postgres -d call -tAc "$q_donos") == call ]]'

echo "7. as unidades do systemd"
mkdir -p "$tmp/units"
sed -e "s|__USUARIO__|$USER|" -e "s|__REPO__|$raiz|" "$wsl/call-backup.service" >"$tmp/units/call-backup.service"
install -m 644 "$wsl/call-backup.timer" "$tmp/units/"
confere "o systemd-analyze aceita o serviço e o timer" \
    'systemd-analyze verify "$tmp/units/call-backup.timer" "$tmp/units/call-backup.service"'
confere "o timer é diário, de madrugada, e persistente" \
    'grep -qx "OnCalendar=\*-\*-\* 04:00" "$wsl/call-backup.timer" && grep -qx "Persistent=true" "$wsl/call-backup.timer"'

echo
if ((falhas)); then
    echo "$falhas conferência(s) falharam."
    exit 1
fi
echo "Tudo certo."
