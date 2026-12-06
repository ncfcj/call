#!/bin/bash
# Faz o deploy pedido no GitHub: o workflow "Deploy do servidor" (Actions → Run workflow) cria um
# deployment no ambiente "producao", e este script, chamado a cada minuto pelo call-deploy.timer,
# acha o deployment novo, roda o atualizar.sh no commit dele e devolve o resultado ao GitHub.
# O PC só faz chamadas de saída ao GitHub: nada entra, e nenhum código de fora roda aqui além do
# commit da main que o atualizar.sh confere.
#
# Precisa de ~/call-env/github.env com GITHUB_TOKEN: um token fine-grained só deste repositório,
# com a permissão "Deployments: Read and write" (o instalar-deploy.sh pede). Guia: LEIA.md, seção 3.8.
# O repositório é público: a descrição do status que vai ao GitHub não leva nada do log; o log fica
# no PC (journalctl -u call-deploy).
#
# Os testes trocam o GitHub, o atualizar.sh e a pasta do estado por CALL_GITHUB_API,
# CALL_ATUALIZAR e CALL_DEPLOY_ESTADO.
set -euo pipefail

# Tudo numa função: o atualizar.sh troca o código da pasta, este arquivo junto.
main() {
    cd "$(dirname "$0")"
    . ./comum.sh

    local api=${CALL_GITHUB_API:-https://api.github.com}
    local repo=${CALL_GITHUB_REPO:-ncfcj/call}
    local ambiente=${CALL_DEPLOY_AMBIENTE:-producao}
    local atualizar=${CALL_ATUALIZAR:-$PWD/atualizar.sh}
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

    local resposta id sha
    resposta=$(github GET "$api/repos/$repo/deployments?environment=$ambiente&per_page=1")
    read -r id sha < <(python3 -c '
import json, sys
d = json.load(sys.stdin)
print(d[0]["id"], d[0]["sha"]) if d else print("", "")' <<<"$resposta")
    [[ -n $id ]] || exit 0

    local ultimo=0
    [[ -f $estado/deploy-ultimo ]] && ultimo=$(<"$estado/deploy-ultimo")
    ((id > ultimo)) || exit 0

    # Gravado antes de rodar: um deploy que derruba o script não se repete a cada minuto.
    echo "$id" >"$estado/deploy-ultimo"
    echo "Deployment $id: commit $sha."
    status "$api/repos/$repo/deployments/$id/statuses" in_progress "Atualizando o servidor no PC para ${sha:0:7}"

    if "$atualizar" --ref "$sha"; then
        status "$api/repos/$repo/deployments/$id/statuses" success "No ar no PC: ${sha:0:7}"
        echo "Deployment $id no ar."
    else
        status "$api/repos/$repo/deployments/$id/statuses" failure \
            "Falhou no PC; a versão anterior continua no ar se voltou. Log: journalctl -u call-deploy"
        echo "Deployment $id falhou." >&2
        exit 1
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
