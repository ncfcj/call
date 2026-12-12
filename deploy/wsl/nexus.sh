#!/bin/bash
# O Nexus no PC: a mídia própria que vai substituir o LiveKit (repositório ncfcj/nexus). Roda ao
# lado do LiveKit, com portas próprias, enquanto o desktop não usa o Nexus. Guia: LEIA.md, seção 7.
# Uso: deploy/wsl/nexus.sh ligar | estado | teste [minutos] [bots] | atualizar <commit>
#
#   ligar   gera o segredo na primeira vez (~/call-env/nexus.env), põe NEXUS_URL e NEXUS_SEGREDO no
#           call.env, sobe o Nexus e recria o server. Pode rodar de novo. Não mexe no LiveKit.
#   estado  mostra o contêiner e as métricas do Nexus.
#   atualizar  troca o Nexus pela imagem de um commit (ghcr.io/ncfcj/nexus-sfu:sha-xxxxxxx) e volta
#           para a anterior se a nova não ficar saudável. O deploy-github.sh chama este a cada
#           deployment do ncfcj/nexus (workflow "Deploy" de lá).
#   teste   põe bots numa sala do Nexus (padrão: 5 bots por 60 minutos) e mostra o que cada um
#           recebeu. Os bots rodam aqui no PC e mandam a mídia para o IP público, então dependem
#           de o roteador aceitar o próprio IP (NAT loopback).
set -euo pipefail

cd "$(dirname "$0")"
. ./comum.sh
umask 077

env=$CALL_ENV_DIR/call.env
segredo_env=$CALL_ENV_DIR/nexus.env
imagem=$CALL_NEXUS_IMAGEM   # do comum.sh: a do último deploy, ou a main
repositorio_da_imagem=ghcr.io/ncfcj/nexus-sfu

valor() { sed -n "s/^$1=//p" "$2" | tail -n 1; }

# Põe CHAVE=VALOR no call.env: troca a linha se existir, acrescenta se não. Sem passar o valor por
# um padrão do sed.
define() {
    if grep -q "^$1=" "$env"; then
        CHAVE=$1 VALOR=$2 awk 'BEGIN { c = ENVIRON["CHAVE"] "=" }
            index($0, c) == 1 { $0 = c ENVIRON["VALOR"] }
            { print }' "$env" >"$env.novo"
        mv -f "$env.novo" "$env"
    else
        printf '%s=%s\n' "$1" "$2" >>"$env"
    fi
}

recria_server() {
    docker compose up -d --no-build --force-recreate server
    if ! espera_saude 60; then
        echo "O server não voltou no /health em 60 s. Fim do log:" >&2
        docker compose logs --tail 30 server >&2
        exit 1
    fi
}

espera_nexus() {
    local fim=$((SECONDS + 60)) id
    id=$(docker compose ps -q nexus)
    while ((SECONDS < fim)); do
        [[ $(docker inspect -f '{{.State.Health.Status}}' "$id" 2>/dev/null) == healthy ]] && return 0
        sleep 2
    done
    return 1
}

ligar() {
    local origem dominio url segredo
    origem=$(valor WEB_ORIGIN "$env")
    dominio=${origem#https://}
    if [[ -z $dominio || $dominio == "$origem" ]]; then
        echo "O WEB_ORIGIN do $env não é um https://<domínio>." >&2
        exit 1
    fi
    # Os apps abrem a sinalização no próprio server, que repassa ao Nexus dentro do compose.
    url=wss://$dominio/nexus/rtc

    if ! docker pull -q "$imagem" >/dev/null; then
        echo "Não baixei $imagem. O repositório do Nexus é privado: entre no ghcr uma vez com um" >&2
        echo "token do GitHub que tenha read:packages (LEIA.md, seção 7.1):" >&2
        echo "  docker login ghcr.io -u ncfcj" >&2
        exit 1
    fi

    if [[ ! -f $segredo_env ]]; then
        printf 'NEXUS_SEGREDO=%s\n' "$(openssl rand -hex 32)" >"$segredo_env"
        echo "Criei $segredo_env com o segredo do Nexus."
    fi
    chmod 600 "$segredo_env"
    segredo=$(valor NEXUS_SEGREDO "$segredo_env")

    export COMPOSE_PROFILES=${COMPOSE_PROFILES:+$COMPOSE_PROFILES,}nexus
    docker compose up -d nexus
    if ! espera_nexus; then
        echo "O Nexus não ficou saudável em 60 s. Fim do log:" >&2
        docker compose logs --tail 30 nexus >&2
        exit 1
    fi

    if [[ $(valor NEXUS_URL "$env") != "$url" || $(valor NEXUS_SEGREDO "$env") != "$segredo" ]]; then
        define NEXUS_URL "$url"
        define NEXUS_SEGREDO "$segredo"
        recria_server
    fi
    echo "Nexus ligado: o server entrega $url no token do Nexus. O LiveKit continua igual."
    echo "Precisa, fora daqui: ${CALL_NEXUS_UDP:-7892}/UDP aberta no roteador e nos firewalls para"
    echo "este PC (LEIA.md, seção 7). O túnel não muda: a sinalização passa pelo server."
}

atualizar() {
    local sha=${1:-} nova anterior=$imagem
    if [[ ! $sha =~ ^[0-9a-f]{7,40}$ ]]; then
        echo "Uso: $0 atualizar <commit do ncfcj/nexus>" >&2
        exit 2
    fi
    if [[ ! -f $segredo_env ]]; then
        echo "O Nexus está desligado (rode: $0 ligar)." >&2
        exit 1
    fi
    nova=$repositorio_da_imagem:sha-${sha:0:7}
    if ! docker pull -q "$nova" >/dev/null; then
        echo "Não baixei $nova. Ou o workflow ainda não a publicou, ou falta o docker login no" >&2
        echo "ghcr (LEIA.md, seção 7.1)." >&2
        exit 1
    fi

    export COMPOSE_PROFILES=${COMPOSE_PROFILES:+$COMPOSE_PROFILES,}nexus
    printf '%s\n' "$nova" >"$CALL_ENV_DIR/nexus-imagem"
    if CALL_NEXUS_IMAGEM=$nova docker compose up -d nexus && espera_nexus; then
        echo "Nexus no ar com $nova."
        return 0
    fi

    echo "O Nexus em $nova não ficou saudável em 60 s. Fim do log:" >&2
    docker compose logs --tail 30 nexus >&2
    printf '%s\n' "$anterior" >"$CALL_ENV_DIR/nexus-imagem"
    if CALL_NEXUS_IMAGEM=$anterior docker compose up -d nexus && espera_nexus; then
        echo "Voltei para $anterior, que está no ar." >&2
    else
        echo "Voltei para $anterior, mas ela também não ficou saudável. Veja: docker compose logs nexus" >&2
    fi
    exit 1
}

estado() {
    if [[ ! -f $segredo_env ]]; then
        echo "Nexus: desligado (rode: $0 ligar)"
        return
    fi
    echo "O server usa: $(valor NEXUS_URL "$env")"
    echo "Imagem: $imagem"
    docker compose ps --format '{{.Service}}: {{.Status}}' nexus 2>/dev/null
    docker compose logs --tail 200 nexus 2>/dev/null | grep -E "no ar|IP público" | tail -n 2 || true
    docker compose exec -T nexus curl -fsS http://127.0.0.1:7890/metrics 2>/dev/null | grep -v '^#' || true
}

teste() {
    local minutos=${1:-60} bots=${2:-5} pasta i
    if [[ ! -f $segredo_env ]]; then
        echo "O Nexus está desligado." >&2
        exit 1
    fi
    pasta=$(mktemp -d)
    echo "$bots bots na sala \"teste\" por $minutos minutos. Resultado em $pasta."
    for ((i = 1; i <= bots; i++)); do
        docker run --rm --network "${COMPOSE_PROJECT_NAME:-call}_default" --env-file "$segredo_env" \
            -e RUST_LOG=warn --entrypoint nexus-bot "$imagem" \
            ws://nexus:7890/rtc teste "bot-$i" $((minutos * 60)) >"$pasta/bot-$i.json" &
        sleep 1
    done
    wait
    python3 - "$pasta" <<'PY'
import glob, json, sys
problemas = 0
for arquivo in sorted(glob.glob(sys.argv[1] + "/bot-*.json")):
    try:
        r = json.load(open(arquivo))
    except ValueError:
        print(f"{arquivo}: o bot não terminou (veja o log acima)")
        problemas += 1
        continue
    linha = [f"bot {r['voce']}: mandou {r['enviados']}"]
    for de, x in sorted(r["recebidos"].items()):
        linha.append(f"de {de}: {x['quadros']} (faltaram {x['faltaram']}, atraso {x['atraso_mediano_ms']:.1f} ms)")
        problemas += x["faltaram"] > 0
    print("; ".join(linha))
print("Sem perda." if not problemas else f"{problemas} problema(s).")
PY
    estado
}

case ${1:-} in
    ligar) precisa_docker; ligar ;;
    estado) estado ;;
    teste) precisa_docker; shift; teste "$@" ;;
    atualizar) precisa_docker; shift; atualizar "$@" ;;
    *)
        echo "Uso: $0 ligar | estado | teste [minutos] [bots] | atualizar <commit>" >&2
        exit 2
        ;;
esac
