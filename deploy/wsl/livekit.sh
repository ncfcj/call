#!/bin/bash
# Liga ou desliga o LiveKit no PC (issue 12), no lugar do LiveKit Cloud. Guia: LEIA.md, seção 6.
# Uso: deploy/wsl/livekit.sh ligar | desligar | estado
#
#   ligar     gera as chaves na primeira vez (~/call-env/livekit.env), guarda o LiveKit Cloud do
#             call.env em ~/call-env/livekit-cloud.env, aponta o call.env para
#             wss://livekit.<domínio> e sobe o LiveKit. Os apps pegam o endereço novo ao entrar na
#             voz, sem release.
#   desligar  volta o call.env para o LiveKit Cloud guardado e para o LiveKit. As chaves ficam
#             guardadas para ligar de novo.
#   estado    mostra qual LiveKit o server usa.
#
# Trocar de LiveKit derruba quem está na voz naquela hora: os apps reconectam ao entrar de novo.
set -euo pipefail

cd "$(dirname "$0")"
. ./comum.sh
umask 077

env=$CALL_ENV_DIR/call.env
chaves=$CALL_ENV_DIR/livekit.env
guardadas=$CALL_ENV_DIR/livekit.env.desligado
nuvem=$CALL_ENV_DIR/livekit-cloud.env

valor() { sed -n "s/^$1=//p" "$2" | tail -n 1; }

# Troca o valor da linha $1= do call.env por $2, sem passar o valor por um padrão do sed.
troca() {
    CHAVE=$1 VALOR=$2 awk 'BEGIN { c = ENVIRON["CHAVE"] "=" }
        index($0, c) == 1 { $0 = c ENVIRON["VALOR"] }
        { print }' "$env" >"$env.novo"
    mv -f "$env.novo" "$env"
}

# O server só lê o call.env ao subir.
recria_server() {
    docker compose up -d --no-build --force-recreate server
    if ! espera_saude 60; then
        echo "O server não voltou no /health em 60 s. Fim do log:" >&2
        docker compose logs --tail 30 server >&2
        exit 1
    fi
}

espera_livekit() {
    local fim=$((SECONDS + 60)) id
    id=$(docker compose ps -q livekit)
    while ((SECONDS < fim)); do
        [[ $(docker inspect -f '{{.State.Health.Status}}' "$id" 2>/dev/null) == healthy ]] && return 0
        sleep 2
    done
    return 1
}

ligar() {
    local origem dominio url
    origem=$(valor WEB_ORIGIN "$env")
    dominio=${origem#https://}
    if [[ -z $dominio || $dominio == "$origem" ]]; then
        echo "O WEB_ORIGIN do $env não é um https://<domínio>." >&2
        exit 1
    fi
    url=wss://livekit.$dominio

    if [[ ! -f $chaves ]]; then
        if [[ -f $guardadas ]]; then
            mv "$guardadas" "$chaves"
        else
            printf 'LIVEKIT_API_KEY=API%s\nLIVEKIT_API_SECRET=%s\n' \
                "$(openssl rand -hex 6)" "$(openssl rand -hex 32)" >"$chaves"
            echo "Criei $chaves com as chaves do LiveKit."
        fi
    fi
    chmod 600 "$chaves"

    # Guarda o LiveKit Cloud uma vez só, para o desligar voltar a ele.
    if [[ ! -f $nuvem && $(valor LIVEKIT_URL "$env") != "$url" ]]; then
        grep '^LIVEKIT_' "$env" >"$nuvem"
        echo "Guardei o LiveKit Cloud em $nuvem."
    fi

    export COMPOSE_PROFILES=${COMPOSE_PROFILES:+$COMPOSE_PROFILES,}livekit
    docker compose up -d livekit
    if ! espera_livekit; then
        echo "O LiveKit não ficou saudável em 60 s. Fim do log:" >&2
        docker compose logs --tail 30 livekit >&2
        exit 1
    fi

    troca LIVEKIT_URL "$url"
    troca LIVEKIT_API_KEY "$(valor LIVEKIT_API_KEY "$chaves")"
    troca LIVEKIT_API_SECRET "$(valor LIVEKIT_API_SECRET "$chaves")"
    recria_server
    echo "LiveKit no PC ligado: o server entrega $url aos apps."
    echo "Precisa, fora daqui: o nome público livekit.$dominio -> http://livekit:7880 no túnel, e"
    echo "7882/UDP e 7881/TCP abertas no roteador para este PC (LEIA.md, seção 6)."
}

desligar() {
    if [[ ! -f $nuvem ]]; then
        echo "Não achei $nuvem: não há LiveKit Cloud guardado para voltar." >&2
        exit 1
    fi
    for k in URL API_KEY API_SECRET; do
        troca "LIVEKIT_$k" "$(valor "LIVEKIT_$k" "$nuvem")"
    done
    recria_server
    export COMPOSE_PROFILES=${COMPOSE_PROFILES:+$COMPOSE_PROFILES,}livekit
    docker compose rm -sf livekit
    if [[ -f $chaves ]]; then
        mv -f "$chaves" "$guardadas"
    fi
    echo "De volta ao LiveKit Cloud: o server entrega $(valor LIVEKIT_URL "$env") aos apps."
}

estado() {
    echo "O server usa: $(valor LIVEKIT_URL "$env")"
    if [[ -f $chaves ]]; then
        echo "LiveKit no PC: ligado ($(docker compose ps --format '{{.Status}}' livekit 2>/dev/null))"
    else
        echo "LiveKit no PC: desligado"
    fi
}

case ${1:-} in
    ligar) precisa_docker; ligar ;;
    desligar) precisa_docker; desligar ;;
    estado) estado ;;
    *)
        echo "Uso: $0 ligar | desligar | estado" >&2
        exit 2
        ;;
esac
