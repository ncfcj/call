#!/bin/bash
# Roda uma vez, na criação do volume do banco (docker-entrypoint-initdb.d da imagem postgres).
# O papel "call" é o do call-server: dono do banco "call", sem superusuário. O "postgres" fica só
# para administrar. As senhas vêm do db.env.
set -euo pipefail

: "${CALL_DB_PASSWORD:?defina CALL_DB_PASSWORD no db.env}"

psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname postgres \
    -v senha="$CALL_DB_PASSWORD" <<'SQL'
CREATE ROLE call LOGIN PASSWORD :'senha' NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION;
CREATE DATABASE call OWNER call;
-- Só o dono e o superusuário se conectam ao banco do Call.
REVOKE CONNECT, TEMPORARY ON DATABASE call FROM PUBLIC;
SQL
