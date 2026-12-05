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
    docker compose build server
    docker compose up -d --no-build server

    if espera_saude 60; then
        echo "Atualizado: o /health responde com o banco ligado ($(saude))."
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

main "$@"
