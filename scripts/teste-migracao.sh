#!/bin/bash
# Testa o deploy/wsl/migrar-banco.sh sem o Neon e sem tocar no Call de produção: um Postgres à
# parte faz o papel do Neon, e o projeto de teste sobe só o banco do PC (sem compilar a imagem).
# Tudo é apagado no fim. Roda no Ubuntu do PC servidor: bash scripts/teste-migracao.sh
set -uo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
wsl=$raiz/deploy/wsl
tmp=$(mktemp -d)
export COMPOSE_PROJECT_NAME=call-teste-migracao
export CALL_ENV_DIR=$tmp/env CALL_BACKUP_DIR=$tmp/backups
neon=call-teste-migracao-neon
porta=55439
senha='s3nh@-de-teste'
url_neon="postgresql://neondb_owner:s3nh%40-de-teste@127.0.0.1:$porta/neondb?sslmode=disable"
url_vazio="postgresql://neondb_owner:s3nh%40-de-teste@127.0.0.1:$porta/vazio?sslmode=disable"
falhas=0

ok() { echo "  ok    $1"; }
falha() { echo "  FALHA $1"; falhas=$((falhas + 1)); }
confere() { if eval "$2"; then ok "$1"; else falha "$1"; fi; }
dc() { (cd "$wsl" && docker compose "$@"); }
migrar() { "$wsl/migrar-banco.sh" "$@" 2>&1; }
neon_sql() { docker exec -i "$neon" psql -U neondb_owner -d "${2:-neondb}" -v ON_ERROR_STOP=1 -qtAc "$1"; }
pc_sql() { dc exec -T db psql -U postgres -d "$1" -v ON_ERROR_STOP=1 -qtAc "$2"; }
sem_senha() { [[ $saida != *"$senha"* && $saida != *"s3nh%40"* ]]; }

limpa() {
    echo "Limpando o projeto de teste..."
    docker rm -f "$neon" >/dev/null 2>&1
    dc down -v --remove-orphans >/dev/null 2>&1
    rm -rf "$tmp"
}
trap limpa EXIT

mkdir -p "$CALL_ENV_DIR" "$CALL_BACKUP_DIR"
printf 'POSTGRES_PASSWORD=teste-postgres\nCALL_DB_PASSWORD=teste-call\n' >"$CALL_ENV_DIR/db.env"
: >"$CALL_ENV_DIR/call.env"

echo "Subindo o banco do PC e o falso Neon..."
docker run -d --name "$neon" -p 127.0.0.1:$porta:5432 -e POSTGRES_USER=neondb_owner \
    -e POSTGRES_PASSWORD="$senha" -e POSTGRES_DB=neondb postgres:17 >/dev/null || exit 1
if ! dc up -d --wait db >/dev/null 2>&1; then
    echo "O banco do PC não subiu."
    exit 1
fi
for _ in $(seq 30); do
    neon_sql "select 1" >/dev/null 2>&1 && break
    sleep 1
done
# Como o do Render: as tabelas do Call e a das migrations do sqlx.
neon_sql "
    CREATE TABLE _sqlx_migrations (version bigint PRIMARY KEY, description text NOT NULL);
    INSERT INTO _sqlx_migrations VALUES (20260101000000, 'inicial'), (20261120000000, 'chamadas');
    CREATE TABLE users (id int PRIMARY KEY, nome text);
    INSERT INTO users SELECT g, 'pessoa ' || g FROM generate_series(1, 4) g;
    CREATE TABLE messages (id int PRIMARY KEY, author int REFERENCES users, texto text);
    INSERT INTO messages SELECT g, 1 + g % 4, 'oi ' || g FROM generate_series(1, 25) g;" || exit 1
# O "branch novo do Neon" da volta: um banco vazio.
neon_sql "CREATE DATABASE vazio" || exit 1

echo "1. sem a URL, recusa e explica"
unset ORIGEM_URL DESTINO_URL
saida=$(migrar --banco call_ensaio)
rc=$?
confere "sai com erro" '[[ $rc -ne 0 ]]'
confere "diz como definir a URL com read -s" '[[ $saida == *"read -rs ORIGEM_URL"* ]]'

echo "2. ida para o call_ensaio"
export ORIGEM_URL=$url_neon
saida=$(migrar --banco call_ensaio)
rc=$?
# MOSTRAR=1 bash scripts/teste-migracao.sh mostra como fica a saída de uma migração.
[[ -n ${MOSTRAR:-} ]] && sed 's/^/        | /' <<<"$saida"
confere "termina bem" '[[ $rc -eq 0 ]]'
confere "messages: 25 e 25" 'grep -Eq "^  messages +25 +25$" <<<"$saida"'
confere "users: 4 e 4" 'grep -Eq "^  users +4 +4$" <<<"$saida"'
confere "a última migration é a mesma" 'grep -Eq "^  migration mais recente +20261120000000 +20261120000000$" <<<"$saida"'
confere "mostra o tempo de cada passo" '[[ $saida == *"Tempo de cada passo"* && $saida == *"pg_restore no PC"* ]]'
confere "o dump fica na pasta dos backups" '[[ -n $(compgen -G "$CALL_BACKUP_DIR/migracao-ida-*.dump") ]]'
confere "não sobra .parcial" '[[ -z $(compgen -G "$CALL_BACKUP_DIR/*.parcial") ]]'
confere "a senha não aparece na saída" 'sem_senha'
confere "as tabelas são do papel call" \
    '[[ $(pc_sql call_ensaio "select string_agg(distinct tableowner, '"','"') from pg_tables where schemaname = '"'public'"'") == call ]]'
confere "o banco call não foi tocado" '[[ $(pc_sql call "select count(*) from pg_tables where schemaname = '"'public'"'") == 0 ]]'

echo "3. um destino com tabelas"
saida=$(migrar --banco call_ensaio)
rc=$?
confere "sem --substituir, recusa com código 2" '[[ $rc -eq 2 && $saida == *"--substituir"* ]]'
confere "e não apaga nada" '[[ $(pc_sql call_ensaio "select count(*) from messages") == 25 ]]'
pc_sql call_ensaio "insert into users values (99, 'só no PC')"
saida=$(migrar --banco call_ensaio --substituir)
rc=$?
confere "com --substituir, troca pelo remoto" \
    '[[ $rc -eq 0 && $(pc_sql call_ensaio "select count(*) from users") == 4 ]]'

echo "4. --so-comparar acusa uma escrita feita depois da cópia"
neon_sql "insert into messages values (26, 2, 'depois')"
saida=$(migrar --banco call_ensaio --so-comparar)
rc=$?
confere "sai com erro" '[[ $rc -ne 0 ]]'
confere "aponta a tabela" 'grep -Eq "^  messages +26 +25 +<- diferente$" <<<"$saida"'
confere "as outras ficam iguais" 'grep -Eq "^  users +4 +4$" <<<"$saida"'

echo "5. ida para o banco call"
saida=$(migrar)
rc=$?
confere "termina bem num banco call sem tabelas" '[[ $rc -eq 0 && $(pc_sql call "select count(*) from messages") == 26 ]]'

echo "6. volta para um banco remoto vazio (o rollback)"
unset ORIGEM_URL
export DESTINO_URL=$url_vazio
pc_sql call "insert into messages values (27, 3, 'escrita no PC')"
saida=$(migrar --volta)
rc=$?
confere "termina bem" '[[ $rc -eq 0 ]]'
confere "o remoto recebe as escritas do PC" '[[ $(neon_sql "select count(*) from messages" vazio) == 27 ]]'
confere "a senha não aparece na saída" 'sem_senha'
saida=$(migrar --volta)
rc=$?
confere "num remoto com tabelas, recusa" '[[ $rc -eq 2 ]]'
saida=$(migrar --volta --substituir)
rc=$?
confere "na volta, --substituir é recusado" '[[ $rc -ne 0 && $saida == *"branch novo do Neon"* ]]'

echo
if ((falhas)); then
    echo "$falhas conferência(s) falharam."
    exit 1
fi
echo "Tudo certo."
