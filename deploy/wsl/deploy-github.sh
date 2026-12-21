#!/bin/bash
# Faz o deploy pedido no GitHub: o workflow "Deploy do servidor" (Actions → Run workflow) cria um
# deployment no ambiente "producao", e este script, chamado a cada minuto pelo call-deploy.timer,
# acha o deployment novo, roda o atualizar.sh no commit dele e devolve o resultado ao GitHub.
# Com o Nexus ligado, faz o mesmo com os deployments do ncfcj/nexus (workflow "Deploy" de lá),
# trocando a imagem dele pelo nexus.sh atualizar.
# O PC só faz chamadas de saída ao GitHub: nada entra, e nenhum código de fora roda aqui além do
# commit da main que o atualizar.sh confere.
#
# Precisa de ~/call-env/github.env com GITHUB_TOKEN: um token fine-grained só deste repositório (e
# do ncfcj/nexus, com o Nexus ligado), com a permissão "Deployments: Read and write" (o
# instalar-deploy.sh pede). Guia: LEIA.md, seção 3.8.
# O repositório é público: a descrição do status que vai ao GitHub não leva nada do log; o log fica
# no PC (journalctl -u call-deploy).
#
# Os testes trocam o GitHub, os repositórios, o atualizar.sh, o nexus.sh e a pasta do estado por
# CALL_GITHUB_API, CALL_GITHUB_REPO, CALL_NEXUS_REPO, CALL_ATUALIZAR, CALL_NEXUS_ATUALIZAR e
# CALL_DEPLOY_ESTADO.
set -euo pipefail

# Tudo numa função: o atualizar.sh troca o código da pasta, este arquivo junto.
main() {
    cd "$(dirname "$0")"
    . ./comum.sh

    local api=${CALL_GITHUB_API:-https://api.github.com}
    local repo=${CALL_GITHUB_REPO:-ncfcj/call}
    local repo_nexus=${CALL_NEXUS_REPO:-ncfcj/nexus}
    local ambiente=${CALL_DEPLOY_AMBIENTE:-producao}
    local atualizar=${CALL_ATUALIZAR:-$PWD/atualizar.sh}
    local atualizar_nexus=${CALL_NEXUS_ATUALIZAR:-$PWD/nexus.sh}
    local estado=${CALL_DEPLOY_ESTADO:-$HOME/.local/state/call}

    if [[ -f $CALL_ENV_DIR/github.env ]]; then
        . "$CALL_ENV_DIR/github.env"
    fi
    if [[ -z ${GITHUB_TOKEN:-} ]]; then
        echo "Falta o GITHUB_TOKEN em $CALL_ENV_DIR/github.env (rode o instalar-deploy.sh)." >&2
        exit 1
    fi

    mkdir -p "$estado"
    # Um deploy por vez: o timer não dispara outro enquanto este compila.
    exec 9>"$estado/deploy.lock"
    flock -n 9 || exit 0

    local falhou=
    publica "$repo" deploy-ultimo "$atualizar" --ref || falhou=sim
    # O Nexus só com ele ligado (nexus.sh ligar). O mesmo token precisa ver o repositório dele;
    # se não vir, só avisa no log, e o deploy do Call segue igual.
    if [[ -f $CALL_ENV_DIR/nexus.env ]]; then
        publica "$repo_nexus" deploy-ultimo-nexus "$atualizar_nexus" atualizar || falhou=sim
    fi
    [[ -z $falhou ]]
}

# Publica o deployment mais novo de $1, se ainda não foi feito: roda "$3 $4 <commit>" e grava o
# resultado no GitHub. $2 é o arquivo, na pasta do estado, com o último deployment feito.
publica() {
    local repo=$1 marca=$estado/$2 comando=$3 opcao=$4
    local resposta id sha
    if ! resposta=$(github GET "$api/repos/$repo/deployments?environment=$ambiente&per_page=1"); then
        echo "Não consegui ler os deployments de $repo (o token vê esse repositório?)." >&2
        return 1
    fi
    read -r id sha < <(python3 -c '
import json, sys
d = json.load(sys.stdin)
print(d[0]["id"], d[0]["sha"]) if d else print("", "")' <<<"$resposta")
    [[ -n $id ]] || return 0

    local ultimo=0
    [[ -f $marca ]] && ultimo=$(<"$marca")
    ((id > ultimo)) || return 0

    # Gravado antes de rodar: um deploy que derruba o script não se repete a cada minuto.
    echo "$id" >"$marca"
    echo "Deployment $id de $repo: commit $sha."
    status "$api/repos/$repo/deployments/$id/statuses" in_progress "Atualizando no PC para ${sha:0:7}"

    if "$comando" "$opcao" "$sha"; then
        status "$api/repos/$repo/deployments/$id/statuses" success "No ar no PC: ${sha:0:7}"
        echo "Deployment $id de $repo no ar."
    else
        status "$api/repos/$repo/deployments/$id/statuses" failure \
            "Falhou no PC; a versão anterior continua no ar se voltou. Log: journalctl -u call-deploy"
        echo "Deployment $id de $repo falhou." >&2
        return 1
    fi
}

# Chamada à API do GitHub com o token. $1 é o método, $2 a URL, $3 o corpo JSON (opcional).
github() {
    local args=(-fsS --max-time 20 -X "$1"
        -H "Authorization: Bearer $GITHUB_TOKEN"
        -H "Accept: application/vnd.github+json"
        -H "X-GitHub-Api-Version: 2022-11-28")
    [[ -n ${3:-} ]] && args+=(-H "Content-Type: application/json" -d "$3")
    curl "${args[@]}" "$2"
}

# Grava o status do deployment. Uma falha aqui não muda o deploy, só avisa no log.
status() {
    local corpo
    corpo=$(python3 -c 'import json, sys; print(json.dumps({"state": sys.argv[1], "description": sys.argv[2][:140]}))' "$2" "$3")
    github POST "$1" "$corpo" >/dev/null || echo "Aviso: não consegui gravar o status \"$2\" no GitHub." >&2
}

main "$@"
