#!/bin/bash
# Instala o Call no Ubuntu do PC servidor: cria os segredos em ~/call-env e sobe o banco e a API.
# Uso: deploy/wsl/instalar.sh [domínio] [--sem-subir]   (ex.: call.exemplo.com.br)
# No terminal, pergunta o domínio se ele não veio no comando.
# --sem-subir só cria os arquivos, sem compilar nem subir nada.
# Pode rodar de novo: o que já existe fica como está. Guia: deploy/wsl/LEIA.md, seção 3.
set -euo pipefail

cd "$(dirname "$0")"
. ./comum.sh

dominio=
subir=sim
for arg in "$@"; do
    case $arg in
    --sem-subir) subir= ;;
    -*)
        echo "Uso: $0 [domínio] [--sem-subir]" >&2
        exit 1
        ;;
    *) dominio=$arg ;;
    esac
done
# Pergunta só num terminal (CALL_PERGUNTAR=1 força, para o teste).
perguntar=
if [[ -t 0 || ${CALL_PERGUNTAR:-} == 1 ]]; then
    perguntar=sim
fi
[[ -n $subir ]] && precisa_docker

umask 077
mkdir -p "$CALL_ENV_DIR"
chmod 700 "$CALL_ENV_DIR"

# As senhas do banco: geradas aqui, ninguém precisa digitá-las.
if [[ ! -f $CALL_ENV_DIR/db.env ]]; then
    {
        echo "# Senhas do Postgres do Call. Geradas pelo instalar.sh; guarde uma cópia no gerenciador."
        echo "POSTGRES_PASSWORD=$(openssl rand -hex 24)"
        echo "CALL_DB_PASSWORD=$(openssl rand -hex 24)"
    } >"$CALL_ENV_DIR/db.env"
    echo "Criei $CALL_ENV_DIR/db.env com as senhas do banco."
fi

dominio_valido() { [[ $1 =~ ^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$ ]]; }

if [[ ! -f $CALL_ENV_DIR/call.env ]]; then
    while ! dominio_valido "$dominio"; do
        if [[ -z $perguntar ]]; then
            echo "Uso: $0 <domínio>   (ex.: call.exemplo.com.br)" >&2
            exit 1
        fi
        [[ -n $dominio ]] && echo "Domínio inválido: $dominio" >&2
        read -rp "Endereço do Call (ex.: call.exemplo.com.br): " dominio
        dominio=${dominio,,}
    done
    senha_call=$(sed -n 's/^CALL_DB_PASSWORD=//p' "$CALL_ENV_DIR/db.env")
    sed -e "s|__DOMINIO__|$dominio|" -e "s|__JWT__|$(openssl rand -hex 48)|" \
        -e "s|__SENHA_CALL__|$senha_call|" call.env.example >"$CALL_ENV_DIR/call.env"
    echo "Criei $CALL_ENV_DIR/call.env."
fi
chmod 600 "$CALL_ENV_DIR/db.env" "$CALL_ENV_DIR/call.env"

if [[ -z $subir ]]; then
    echo "Configuração pronta em $CALL_ENV_DIR (--sem-subir: nada foi compilado nem subiu)."
    exit 0
fi

# A primeira compilação demora (muitos minutos); as seguintes usam o cache.
docker compose build server
docker compose up -d
if ! espera_saude 120; then
    docker compose ps >&2
    docker compose logs --tail 40 server >&2
    echo "O Call não respondeu no /health." >&2
    exit 1
fi
echo "No ar: http://127.0.0.1:$CALL_PORTA/health responde com o banco ligado."
echo
echo "Agora, guarde no gerenciador de senhas o conteúdo destes dois arquivos (sem eles, um backup"
echo "não volta a ser um Call): $CALL_ENV_DIR/db.env e $CALL_ENV_DIR/call.env"
echo "Para vê-los: cat $CALL_ENV_DIR/db.env $CALL_ENV_DIR/call.env"
