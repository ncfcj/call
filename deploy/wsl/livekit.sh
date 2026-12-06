#!/bin/bash
# O LiveKit no PC (issue 12): a voz do Call, sem o LiveKit Cloud. Guia: LEIA.md, seção 6.
# Uso: deploy/wsl/livekit.sh ligar | estado | salas
#
#   ligar   gera as chaves na primeira vez (~/call-env/livekit.env), aponta o call.env para
#           wss://livekit.<domínio> e sobe o LiveKit e o painel (Prometheus e Grafana). Os apps
#           pegam o endereço novo ao entrar na voz, sem release. Pode rodar de novo.
#   estado  mostra qual LiveKit o server usa e como estão os contêineres.
#   salas   lista as salas de voz abertas agora e quem está em cada uma.
#
# Ligar derruba quem está na voz naquela hora: os apps reconectam ao entrar de novo.
set -euo pipefail

cd "$(dirname "$0")"
. ./comum.sh
umask 077

env=$CALL_ENV_DIR/call.env
chaves=$CALL_ENV_DIR/livekit.env
# As chaves de antes, se um livekit.sh antigo as tirou do lugar.
guardadas=$CALL_ENV_DIR/livekit.env.desligado
lk_cli=livekit/livekit-cli:v2.20.2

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

    export COMPOSE_PROFILES=${COMPOSE_PROFILES:+$COMPOSE_PROFILES,}livekit
    docker compose up -d livekit prometheus grafana
    if ! espera_livekit; then
        echo "O LiveKit não ficou saudável em 60 s. Fim do log:" >&2
        docker compose logs --tail 30 livekit >&2
        exit 1
    fi

    if [[ $(valor LIVEKIT_URL "$env") != "$url" ||
        $(valor LIVEKIT_API_KEY "$env") != "$(valor LIVEKIT_API_KEY "$chaves")" ||
        $(valor LIVEKIT_API_SECRET "$env") != "$(valor LIVEKIT_API_SECRET "$chaves")" ]]; then
        troca LIVEKIT_URL "$url"
        troca LIVEKIT_API_KEY "$(valor LIVEKIT_API_KEY "$chaves")"
        troca LIVEKIT_API_SECRET "$(valor LIVEKIT_API_SECRET "$chaves")"
        recria_server
    fi
    echo "LiveKit no PC ligado: o server entrega $url aos apps."
    echo "Painel: http://localhost:${CALL_GRAFANA_PORTA:-3001} neste PC."
    echo "Precisa, fora daqui: o nome público livekit.$dominio -> http://livekit:7880 no túnel, e"
    echo "7882/UDP e 7881/TCP abertas no roteador para este PC (LEIA.md, seção 6)."
}

estado() {
    echo "O server usa: $(valor LIVEKIT_URL "$env")"
    if [[ -f $chaves ]]; then
        docker compose ps --format '{{.Service}}: {{.Status}}' livekit prometheus grafana 2>/dev/null
    else
        echo "LiveKit no PC: desligado (rode: $0 ligar)"
    fi
}

# Fala com o LiveKit pela rede do compose, com as chaves do livekit.env.
lk() {
    docker run --rm --network "${COMPOSE_PROJECT_NAME:-call}_default" --env-file "$chaves" \
        -e LIVEKIT_URL=http://livekit:7880 "$lk_cli" "$@"
}

salas() {
    if [[ ! -f $chaves ]]; then
        echo "O LiveKit do PC está desligado." >&2
        exit 1
    fi
    local nomes
    nomes=$(lk room list --json | python3 -c '
import json, sys
for s in json.load(sys.stdin).get("rooms", []):
    print(s["name"])')
    if [[ -z $nomes ]]; then
        echo "Nenhuma sala de voz aberta."
        return
    fi
    while read -r sala; do
        echo "== $sala"
        lk room participants list "$sala"
    done <<<"$nomes"
}

case ${1:-} in
    ligar) precisa_docker; ligar ;;
    estado) estado ;;
    salas) precisa_docker; salas ;;
    *)
        echo "Uso: $0 ligar | estado | salas" >&2
        exit 2
        ;;
esac
