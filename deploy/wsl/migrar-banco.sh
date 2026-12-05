#!/bin/bash
# Leva o banco do Call de um Postgres remoto (o Neon) para o banco do PC, ou de volta.
# Rode no Ubuntu do PC servidor. Guia: deploy/wsl/LEIA.md, seção 5.
#
# Ida (do Neon para o PC), com a URL numa variável que não aparece na tela nem no histórico:
#   read -rs ORIGEM_URL && export ORIGEM_URL
#   deploy/wsl/migrar-banco.sh [--banco <nome>] [--substituir]
# Volta (o rollback: do PC para um banco remoto vazio, como um branch novo do Neon):
#   read -rs DESTINO_URL && export DESTINO_URL
#   deploy/wsl/migrar-banco.sh --volta [--banco <nome>]
# Só comparar os dois lados, sem copiar nada: acrescente --so-comparar.
#
# --banco      o banco do PC (padrão call; o ensaio usa call_ensaio)
# --substituir apaga e recria o banco do PC se ele já tiver tabelas (sem isso, recusa)
#
# O dump fica em CALL_BACKUP_DIR (o do backup.env, ou /mnt/d/call-backups). No fim, compara a
# contagem de cada tabela e a última migration nos dois lados e sai com erro se algo diferir.
set -euo pipefail

cd "$(dirname "$0")"
. ./comum.sh
if [[ -f $CALL_ENV_DIR/backup.env ]]; then
    . "$CALL_ENV_DIR/backup.env"
fi
CALL_BACKUP_DIR=${CALL_BACKUP_DIR:-/mnt/d/call-backups}
PG_IMAGEM=postgres:17

uso() {
    echo "Uso: $0 [--volta] [--banco <nome>] [--substituir] [--so-comparar]" >&2
    exit 1
}

banco=call
substituir=
volta=
so_comparar=
while (($#)); do
    case $1 in
    --banco)
        [[ -n ${2:-} ]] || uso
        banco=$2
        shift 2
        ;;
    --substituir) substituir=1 && shift ;;
    --volta) volta=1 && shift ;;
    --so-comparar) so_comparar=1 && shift ;;
    *) uso ;;
    esac
done
if [[ ! $banco =~ ^[a-z_][a-z0-9_]*$ ]]; then
    echo "Nome de banco inválido: $banco" >&2
    exit 1
fi

# A URL remota: nunca vai para um argumento (apareceria no ps e no histórico), só para o ambiente.
var=ORIGEM_URL
if [[ -n $volta ]]; then
    var=DESTINO_URL
    if [[ -n $substituir ]]; then
        echo "Na volta, o destino remoto precisa estar vazio: use um branch novo do Neon." >&2
        exit 1
    fi
fi
if [[ -z ${!var:-} ]]; then
    echo "Defina a $var sem que ela apareça na tela: read -rs $var && export $var" >&2
    exit 1
fi
PG_REMOTO=${!var}
if [[ ! $PG_REMOTO =~ ^postgres(ql)?:// ]]; then
    echo "A $var não parece uma URL do Postgres (postgresql://...)." >&2
    exit 1
fi
if [[ $PG_REMOTO != *sslmode=* ]]; then
    [[ $PG_REMOTO == *\?* ]] && PG_REMOTO+="&sslmode=require" || PG_REMOTO+="?sslmode=require"
fi
export PG_REMOTO

precisa_docker

# $1: um script de bash rodado num postgres:17 descartável, com a URL em $PG_REMOTO; o resto vira
# $1, $2... do script. A rede do host alcança o Neon e os testes locais.
remoto() {
    local script=$1
    shift
    docker run --rm -i --network host -e PG_REMOTO "$PG_IMAGEM" bash -c "$script" _ "$@"
}

# Uma consulta no banco do PC ou no remoto, com o resultado sem enfeite.
consulta() {
    if [[ $1 == local ]]; then
        docker compose exec -T db psql -U postgres -d "$banco" -v ON_ERROR_STOP=1 -tAc "$2"
    else
        remoto 'psql "$PG_REMOTO" -v ON_ERROR_STOP=1 -tAc "$1"' "$2"
    fi
}

# Uma linha "tabela contagem" por tabela de public, em ordem.
contagens() {
    local sql
    sql=$(consulta "$1" "SELECT string_agg(format('SELECT %L, count(*) FROM public.%I', \
tablename, tablename), ' UNION ALL ') FROM pg_tables WHERE schemaname = 'public'")
    if [[ -n $sql ]]; then
        consulta "$1" "$sql" | tr '|' ' ' | LC_ALL=C sort
    fi
}

ultima_migracao() {
    if [[ $(consulta "$1" "SELECT to_regclass('public._sqlx_migrations') IS NOT NULL") == t ]]; then
        consulta "$1" "SELECT coalesce(max(version)::text, '-') FROM public._sqlx_migrations"
    else
        echo "-"
    fi
}

tabelas() {
    consulta "$1" "SELECT count(*) FROM pg_tables WHERE schemaname = 'public'"
}

banco_local_existe() {
    [[ $(docker compose exec -T db psql -U postgres -tAc \
        "SELECT count(*) FROM pg_database WHERE datname = '$banco'") == 1 ]]
}

# O banco do PC, do papel call, como o initdb cria o "call".
recriar_banco_local() {
    docker compose exec -T db psql -U postgres -v ON_ERROR_STOP=1 -q \
        -c "SET client_min_messages TO warning" \
        -c "DROP DATABASE IF EXISTS $banco WITH (FORCE)" \
        -c "CREATE DATABASE $banco OWNER call" \
        -c "REVOKE CONNECT, TEMPORARY ON DATABASE $banco FROM PUBLIC"
}

server_rodando() {
    docker compose ps --status running --services 2>/dev/null | grep -qx server
}

tempos=()
passo() {
    local nome=$1 inicio=$SECONDS
    shift
    echo "== $nome"
    "$@"
    tempos+=("$(printf '  %-28s %5d s' "$nome" $((SECONDS - inicio)))")
}

preparar_destino_local() {
    local n
    if ! banco_local_existe; then
        recriar_banco_local
        return
    fi
    n=$(tabelas local)
    if ((n > 0)); then
        if [[ -z $substituir ]]; then
            echo "O banco $banco do PC já tem tabelas. Para apagá-lo e trazer o remoto no lugar, rode" >&2
            echo "de novo com --substituir (faça um backup antes, se ele importar)." >&2
            exit 2
        fi
        echo "   apagando o banco $banco do PC (--substituir)"
        recriar_banco_local
    fi
}

conferir_destino_remoto() {
    local n
    n=$(tabelas remoto)
    if ((n > 0)); then
        echo "O banco remoto já tem tabelas. Na volta, use um banco vazio (um branch novo do Neon)." >&2
        exit 2
    fi
}

dump=
parcial=
trap '[[ -n $parcial ]] && rm -f -- "$parcial"' EXIT

novo_dump() {
    if [[ ! -d $CALL_BACKUP_DIR ]]; then
        echo "A pasta $CALL_BACKUP_DIR não existe. Crie-a ou defina CALL_BACKUP_DIR." >&2
        exit 1
    fi
    dump=$CALL_BACKUP_DIR/migracao-$1-$(date +%F-%H%M%S).dump
    parcial=$dump.parcial
}

dump_remoto() {
    novo_dump ida
    remoto 'pg_dump "$PG_REMOTO" --format=custom --no-owner --no-privileges' >"$parcial"
    [[ -s $parcial ]] || { echo "O dump ficou vazio." >&2 && exit 1; }
    mv -f -- "$parcial" "$dump"
    parcial=
    echo "   $dump ($(du -h "$dump" | cut -f1))"
}

dump_local() {
    novo_dump volta
    docker compose exec -T db pg_dump -U postgres --format=custom --no-owner --no-privileges \
        "$banco" >"$parcial"
    [[ -s $parcial ]] || { echo "O dump ficou vazio." >&2 && exit 1; }
    mv -f -- "$parcial" "$dump"
    parcial=
    echo "   $dump ($(du -h "$dump" | cut -f1))"
}

restaurar_local() {
    docker compose exec -T db pg_restore -U postgres -d "$banco" --no-owner --no-privileges \
        --role=call --exit-on-error <"$dump"
}

restaurar_remoto() {
    remoto 'pg_restore -d "$PG_REMOTO" --no-owner --no-privileges --exit-on-error' <"$dump"
}

# Compara origem e destino; devolve 1 se algo diferir.
comparar() {
    local origem=$1 destino=$2 rotulo_o=$3 rotulo_d=$4 mig_o mig_d diferentes=0
    echo
    LC_ALL=C join -a 1 -a 2 -e '-' -o 0,1.2,2.2 <(contagens "$origem") <(contagens "$destino") |
        awk -v o="$rotulo_o" -v d="$rotulo_d" '
            BEGIN { printf "  %-30s %16s %16s\n", "tabela", o, d }
            { printf "  %-30s %16s %16s%s\n", $1, $2, $3, ($2 == $3 ? "" : "   <- diferente") }
            $2 != $3 { n++ }
            END { exit n > 0 }' || diferentes=1
    mig_o=$(ultima_migracao "$origem")
    mig_d=$(ultima_migracao "$destino")
    # Sem acento no rótulo: o printf conta bytes, e o "ú" desalinharia a coluna.
    printf "  %-30s %16s %16s%s\n" "migration mais recente" "$mig_o" "$mig_d" \
        "$([[ $mig_o == "$mig_d" ]] || echo "   <- diferente")"
    [[ $mig_o == "$mig_d" ]] || diferentes=1
    echo
    return $diferentes
}

if [[ -n $volta ]]; then
    origem=local destino=remoto rotulos=("PC:$banco" "remoto")
else
    origem=remoto destino=local rotulos=("remoto" "PC:$banco")
fi

if [[ -n $so_comparar ]]; then
    if comparar "$origem" "$destino" "${rotulos[@]}"; then
        echo "Iguais."
        exit 0
    fi
    echo "Há diferenças (as escritas feitas depois da cópia também aparecem aqui)." >&2
    exit 1
fi

if [[ -z $volta && $banco == call ]] && server_rodando; then
    echo "O call-server está no ar e usa o banco call. Pare-o antes: docker compose stop server" >&2
    exit 1
fi

if [[ -n $volta ]]; then
    passo "conferir o destino remoto" conferir_destino_remoto
    passo "pg_dump do PC" dump_local
    passo "pg_restore no remoto" restaurar_remoto
else
    passo "preparar o banco $banco" preparar_destino_local
    passo "pg_dump do remoto" dump_remoto
    passo "pg_restore no PC" restaurar_local
fi
# Fora do passo: o comparar devolve 1 quando difere, e isso não deve parar o script antes do resumo.
resultado=0
inicio=$SECONDS
echo "== comparar"
comparar "$origem" "$destino" "${rotulos[@]}" || resultado=1
tempos+=("$(printf '  %-28s %5d s' comparar $((SECONDS - inicio)))")

echo "Tempo de cada passo:"
printf '%s\n' "${tempos[@]}"
if ((resultado)); then
    echo "A cópia terminou, mas as contagens ou a migration diferem (veja acima)." >&2
    echo "Escritas feitas na origem durante a cópia explicam poucas linhas a mais nela." >&2
    exit 1
fi
echo "Migração concluída: as contagens e a última migration são iguais nos dois lados."
