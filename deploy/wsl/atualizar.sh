#!/bin/bash
# Atualiza o call-server para a main do GitHub e volta para a versão anterior se a nova não subir.
# Uso: deploy/wsl/atualizar.sh [--sem-pull]
# --sem-pull compila o que já está na pasta (para testar uma mudança local).
# Atenção: as migrations da versão nova já rodaram quando ela falha e não voltam; por isso só
# mudanças compatíveis no banco.
set -euo pipefail

cd "$(dirname "$0")"
. ./comum.sh
precisa_docker

if [[ ${1:-} != --sem-pull ]]; then
    git -C ../.. pull --ff-only origin main
fi

# Guarda a imagem que está no ar. Se a compilação falhar, nada muda.
anterior=
if docker image inspect "$CALL_IMAGEM:atual" >/dev/null 2>&1; then
    docker tag "$CALL_IMAGEM:atual" "$CALL_IMAGEM:anterior"
    anterior=sim
fi
docker compose build server
docker compose up -d --no-build server

if espera_saude 60; then
    echo "Atualizado: o /health responde com o banco ligado."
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
