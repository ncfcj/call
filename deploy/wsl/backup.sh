#!/bin/bash
# Backup do banco do Call: pg_dump para um disco do Windows, fora do disco virtual do WSL.
# Uso: deploy/wsl/backup.sh                      o backup de hoje (é o que o timer do systemd roda)
#      deploy/wsl/backup.sh --restaurar <arquivo> restaura num banco call_teste e compara as
#                                                 contagens com o banco call (o teste mensal)
# Guarda os 7 backups mais novos (os diários) e, antes deles, o mais novo de cada uma das 4 semanas
# anteriores (os semanais). Apaga o resto.
# As músicas dos grupos e os arquivos das imagens das mensagens ficam de fora: são gigabytes, e quem
# os enviou costuma ter o original.
#
# A configuração fica no ~/call-env/backup.env, criado pelo instalar-backup.sh:
#   CALL_BACKUP_DIR       a pasta dos dumps (padrão /mnt/d/call-backups)
#   CALL_BACKUP_PING_URL  opcional: chamada a cada backup bem feito (o monitor da issue 07)
# Só para teste: CALL_BACKUP_DATA=AAAA-MM-DD faz o backup como se fosse nesse dia.
# Guia: deploy/wsl/LEIA.md, seção 4.
set -euo pipefail

cd "$(dirname "$0")"
. ./comum.sh
if [[ -f $CALL_ENV_DIR/backup.env ]]; then
    . "$CALL_ENV_DIR/backup.env"
fi
CALL_BACKUP_DIR=${CALL_BACKUP_DIR:-/mnt/d/call-backups}
DIARIOS=7
SEMANAIS=4

uso() {
    echo "Uso: $0 [--restaurar <arquivo>]" >&2
    exit 1
}

db() {
    docker compose exec -T db "$@"
}

# O dump em andamento: apagado se o script parar no meio.
parcial=
trap '[[ -n $parcial ]] && rm -f -- "$parcial"' EXIT

fazer_backup() {
    local data=${CALL_BACKUP_DATA:-$(date +%F)}
    if [[ ! $data =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]] || ! date -d "$data" >/dev/null 2>&1; then
        echo "Data inválida: $data" >&2
        exit 1
    fi
    if [[ ! -d $CALL_BACKUP_DIR ]]; then
        echo "A pasta $CALL_BACKUP_DIR não existe. Rode o deploy/wsl/instalar-backup.sh." >&2
        exit 1
    fi

    local final=$CALL_BACKUP_DIR/call-$data.dump
    parcial=$final.parcial
    if ! db pg_dump -U postgres --format=custom \
        --exclude-table-data=public.music_tracks \
        --exclude-table-data=public.message_image_files call >"$parcial"; then
        echo "O pg_dump falhou: nenhum backup novo." >&2
        exit 1
    fi
    if [[ ! -s $parcial ]]; then
        echo "O pg_dump terminou, mas o arquivo ficou vazio: nenhum backup novo." >&2
        exit 1
    fi
    # Lê o dump inteiro sem restaurar nada: um arquivo truncado falha aqui. O --list não serve: só lê o
    # índice, que fica no começo, e aceita um arquivo cortado.
    if ! db pg_restore --file=/dev/null <"$parcial"; then
        echo "O dump está incompleto ou estragado: nenhum backup novo." >&2
        exit 1
    fi
    mv -f -- "$parcial" "$final"
    parcial=

    podar
    echo "backup concluído: $final ($(du -h "$final" | cut -f1))"

    if [[ -n ${CALL_BACKUP_PING_URL:-} ]]; then
        if ! curl -fsS --max-time 10 --retry 2 -o /dev/null "$CALL_BACKUP_PING_URL"; then
            echo "Aviso: o ping do monitor falhou (o backup foi feito)." >&2
        fi
    fi
}

# Os 7 mais novos ficam. Das semanas mais antigas que as deles, fica o mais novo de cada uma das 4
# primeiras. Só toca nos arquivos call-AAAA-MM-DD.dump.
podar() {
    local arquivos f dia semana i=0 semanais=0
    local -A semana_coberta=()
    mapfile -t arquivos < <(find "$CALL_BACKUP_DIR" -maxdepth 1 -type f \
        -name 'call-[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9].dump' -printf '%f\n' | sort -r)
    for f in "${arquivos[@]}"; do
        dia=${f#call-}
        dia=${dia%.dump}
        semana=$(date -d "$dia" +%G-%V)
        if ((i < DIARIOS)); then
            i=$((i + 1))
            semana_coberta[$semana]=1
            continue
        fi
        if [[ -z ${semana_coberta[$semana]:-} ]] && ((semanais < SEMANAIS)); then
            semana_coberta[$semana]=1
            semanais=$((semanais + 1))
            continue
        fi
        rm -f -- "${CALL_BACKUP_DIR:?}/$f"
        echo "apagado: $f"
    done
}

# Uma linha "tabela contagem" por tabela do schema public do banco $1, em ordem. Sem as que o
# backup leva vazias.
contagens() {
    local consulta
    consulta=$(db psql -U postgres -d "$1" -tAc "SELECT string_agg(format('SELECT %L, count(*) \
FROM public.%I', tablename, tablename), ' UNION ALL ') FROM pg_tables WHERE schemaname = 'public' \
AND tablename NOT IN ('music_tracks', 'message_image_files')")
    if [[ -n $consulta ]]; then
        db psql -U postgres -d "$1" -tA -F ' ' -c "$consulta" | LC_ALL=C sort
    fi
}

restaurar() {
    local arquivo=$1
    if [[ ! -s $arquivo ]]; then
        echo "O arquivo $arquivo não existe ou está vazio." >&2
        exit 1
    fi
    echo "Restaurando $arquivo no banco call_teste..."
    db psql -U postgres -v ON_ERROR_STOP=1 -q \
        -c 'DROP DATABASE IF EXISTS call_teste' -c 'CREATE DATABASE call_teste'
    db pg_restore -U postgres --dbname=call_teste --no-owner --no-acl --exit-on-error <"$arquivo"

    local diferentes
    echo
    LC_ALL=C join -a 1 -a 2 -e '-' -o 0,1.2,2.2 <(contagens call) <(contagens call_teste) |
        awk 'BEGIN { printf "%-32s %12s %12s\n", "tabela", "call", "call_teste" }
             { printf "%-32s %12s %12s%s\n", $1, $2, $3, ($2 == $3 ? "" : "   <- diferente") }
             $2 != $3 { d++ }
             END { exit d > 0 }' && diferentes=0 || diferentes=1
    echo

    db psql -U postgres -q -c 'DROP DATABASE call_teste'
    if ((diferentes)); then
        echo "A restauração funcionou, mas há contagens diferentes. É normal nas tabelas que mudaram"
        echo "depois do backup (mensagens novas, sessões); uma tabela vazia no call_teste não é."
    else
        echo "A restauração funcionou: as contagens são iguais. O call_teste já foi apagado."
    fi
}

precisa_docker
case ${1:-} in
"") fazer_backup ;;
--restaurar)
    [[ -n ${2:-} ]] || uso
    restaurar "$2"
    ;;
*) uso ;;
esac
