#!/bin/bash
# Atualiza o call-server para a main do GitHub e volta para a versão anterior se a nova não subir.
# Uso: deploy/wsl/atualizar.sh [--sem-pull | --ref <commit>]
#   (nada)        o último commit da main;
#   --ref <sha>   um commit que já esteja na main (o deploy-github.sh usa este);
#   --sem-pull    o que já está na pasta (para testar uma mudança local).
# Atenção: as migrations da versão nova já rodaram quando ela falha e não voltam; por isso só
# mudanças compatíveis no banco.
set -euo pipefail

# Tudo numa função: o git troca este arquivo no meio, e o bash já leu a função inteira.
main() {
    cd "$(dirname "$0")"
    . ./comum.sh
    precisa_docker

    local ref= sem_pull=
    while (($#)); do
        case $1 in
            --sem-pull) sem_pull=sim ;;
            --ref)
                ref=${2:-}
                [[ -n $ref ]] || { echo "Uso: $0 [--sem-pull | --ref <commit>]" >&2; exit 2; }
                shift
                ;;
            *) echo "Uso: $0 [--sem-pull | --ref <commit>]" >&2; exit 2 ;;
        esac
        shift
    done

    local git=(git -C ../..)
    if [[ -n $ref ]]; then
        "${git[@]}" fetch -q origin main
        if ! "${git[@]}" merge-base --is-ancestor "$ref" origin/main 2>/dev/null; then
            echo "O commit $ref não está na main do GitHub: não publico." >&2
            exit 1
        fi
        "${git[@]}" -c advice.detachedHead=false checkout -q --detach "$ref"
        echo "Código no commit $("${git[@]}" rev-parse --short HEAD)."
    elif [[ -z $sem_pull ]]; then
        "${git[@]}" checkout -q main
        "${git[@]}" pull --ff-only origin main
    fi

    # Guarda a imagem que está no ar. Se a compilação falhar, nada muda.
    local anterior=
    if docker image inspect "$CALL_IMAGEM:atual" >/dev/null 2>&1; then
        docker tag "$CALL_IMAGEM:atual" "$CALL_IMAGEM:anterior"
        anterior=sim
    fi
    if [[ ! -f ${CALL_NEXUS_SSH:-$CALL_ENV_DIR/nexus-deploy} ]]; then
        echo "Falta ${CALL_NEXUS_SSH:-$CALL_ENV_DIR/nexus-deploy} (a chave de leitura do Nexus). Veja a seção 7.1 do deploy/wsl/LEIA.md." >&2
        exit 1
    fi
    docker compose build server
    docker compose up -d --no-build server

    if espera_saude 60; then
        echo "Atualizado: o /health responde com o banco ligado ($(saude))."
        recria_livekit
        exit 0
    fi

    echo "A versão nova não respondeu no /health em 60 s. Fim do log:" >&2
    docker compose logs --tail 40 server >&2
    if [[ -n $anterior ]]; then
        docker tag "$CALL_IMAGEM:anterior" "$CALL_IMAGEM:atual"
        docker compose up -d --no-build --force-recreate server
        if espera_saude 60; then
            echo "Voltei para a versão anterior, que está no ar." >&2
        else
            echo "Voltei para a versão anterior, mas ela também não responde. Veja: docker compose logs server" >&2
        fi
    fi
    exit 1
}

# Recria o LiveKit quando o livekit.yaml mudou desde a última vez que ele subiu com este script (o
# compose não percebe a mudança num arquivo montado). A marca fica em livekit.yaml.sha, na pasta
# dos segredos; sem ela, recria uma vez. Só com o LiveKit ligado; quem estiver na voz cai e o app
# entra de novo sozinho.
recria_livekit() {
    [[ ${COMPOSE_PROFILES:-} == *livekit* ]] || return 0
    local marca=$CALL_ENV_DIR/livekit.yaml.sha atual
    atual=$(sha256sum < livekit.yaml)
    [[ -f $marca && $(< "$marca") == "$atual" ]] && return 0
    echo "O livekit.yaml mudou: recriando o LiveKit."
    if docker compose up -d --force-recreate livekit; then
        printf '%s\n' "$atual" > "$marca"
    else
        echo "O LiveKit não subiu de novo. Veja: docker compose logs livekit" >&2
    fi
}

main "$@"
