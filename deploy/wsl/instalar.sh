#!/bin/bash
# Instala o Call no Ubuntu do PC servidor: cria os segredos em ~/call-env e sobe o banco e a API.
# Uso: deploy/wsl/instalar.sh [domínio] [--sem-subir]   (ex.: call.exemplo.com.br)
# No terminal, pergunta o que falta (o domínio e os valores do call.env); os segredos não aparecem
# na tela. Fora de um terminal, para e pede para preencher o call.env à mão.
# --sem-subir só cria e preenche os arquivos, sem compilar nem subir nada.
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

# Troca o PREENCHA de $1 pelo valor de $2, sem passar o valor por um padrão do sed.
grava() {
    CHAVE=$1 VALOR=$2 awk 'BEGIN { c = ENVIRON["CHAVE"] "=" }
        index($0, c) == 1 && substr($0, length(c) + 1) == "PREENCHA" { $0 = c ENVIRON["VALOR"] }
        { print }' "$CALL_ENV_DIR/call.env" >"$CALL_ENV_DIR/call.env.novo"
    mv -f "$CALL_ENV_DIR/call.env.novo" "$CALL_ENV_DIR/call.env"
}
falta() { grep -q "^$1=PREENCHA$" "$CALL_ENV_DIR/call.env"; }

# $1 chave, $2 pergunta, $3 "secreto" para não ecoar, $4 regex de validação, $5 explicação.
pergunta() {
    local valor
    falta "$1" || return 0
    while true; do
        if [[ $3 == secreto ]]; then
            read -rsp "$2: " valor
            echo
        else
            read -rp "$2: " valor
        fi
        [[ $valor =~ $4 ]] && break
        echo "  $5" >&2
    done
    grava "$1" "$valor"
}

if [[ -n $perguntar ]] && grep -q '=PREENCHA$' "$CALL_ENV_DIR/call.env"; then
    echo
    echo "Os valores do call.env. Os do LiveKit estão no painel do LiveKit Cloud (Settings → Keys) ou"
    echo "no Render (o serviço → Environment). Os marcados como secretos não aparecem enquanto digita."
    pergunta LIVEKIT_URL "URL do LiveKit (wss://...)" '' '^wss?://[^[:space:]]+$' \
        "Precisa começar com wss:// (ou ws://)."
    pergunta LIVEKIT_API_KEY "LIVEKIT_API_KEY" '' '^[^[:space:]]+$' "Não pode ficar vazio nem ter espaço."
    pergunta LIVEKIT_API_SECRET "LIVEKIT_API_SECRET (secreto)" secreto '^[^[:space:]]+$' \
        "Não pode ficar vazio nem ter espaço."
    if falta SIGNUP_CODE; then
        read -rsp "SIGNUP_CODE, o código para criar conta (secreto; Enter gera um): " codigo
        echo
        while [[ -n $codigo && ! $codigo =~ ^[^[:space:]]{16,}$ ]]; do
            echo "  Precisa de 16 caracteres ou mais, sem espaço." >&2
            read -rsp "SIGNUP_CODE (Enter gera um): " codigo
            echo
        done
        if [[ -z $codigo ]]; then
            codigo=$(openssl rand -hex 16)
            echo "  Código gerado. Guarde no gerenciador de senhas; é o que você passa a quem vai"
            echo "  criar conta: $codigo"
        fi
        grava SIGNUP_CODE "$codigo"
    fi
fi

if grep -q '=PREENCHA$' "$CALL_ENV_DIR/call.env"; then
    echo "Falta preencher: rode 'nano $CALL_ENV_DIR/call.env', troque cada PREENCHA e rode de novo." >&2
    exit 2
fi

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
