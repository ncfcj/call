#!/bin/bash
# Atualiza o call-server para a main do GitHub e volta para a versão anterior se a nova não subir.
# Uso: deploy/wsl/atualizar.sh [--sem-pull | --ref <commit>]
#   (nada)        o último commit da main;
#   --ref <sha>   um commit que já esteja na main (o deploy-github.sh usa este);
#   --sem-pull    o que já está na pasta (para testar uma mudança local).
# Atenção: as migrations da versão nova já rodaram quando ela falha e não voltam; por isso só
# mudanças compatíveis no banco. A anterior sobe mesmo com elas (server/src/migrations.rs).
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
        aposenta_livekit
        sobe_painel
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

# O LiveKit saiu do compose em 12/2026 (a voz é só pelo Nexus): o contêiner antigo, se ainda
# estiver lá, para e sai. O livekit.env e as regras 7881/7882 do roteador podem ser apagados à mão.
aposenta_livekit() {
    local antigos
    antigos=$(docker ps -aq --filter label=com.docker.compose.project=call \
        --filter label=com.docker.compose.service=livekit)
    [[ -n $antigos ]] || return 0
    echo "Tirando o LiveKit antigo (a voz agora é só pelo Nexus)."
    # shellcheck disable=SC2086 # um id por palavra
    docker rm -f $antigos >/dev/null
}

# O painel da voz e dos logs (LEIA.md, seções 7.5 e 7.7), se o Nexus estiver ligado. Recria sempre:
# a configuração vem do git, e o contêiner só a lê ao subir. Uma falha aqui não desfaz o deploy.
sobe_painel() {
    [[ -f $CALL_ENV_DIR/nexus.env ]] || return 0
    docker compose up -d --force-recreate prometheus loki alloy grafana ||
        echo "O painel (Grafana, Prometheus, Loki, Alloy) não subiu; o Call segue no ar." >&2
}

main "$@"
