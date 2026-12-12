#!/bin/bash
# Liga o deploy pelo GitHub: pede o token (sem eco), grava o ~/call-env/github.env, marca os
# deployments que já existem como vistos (só os novos são publicados) e instala o timer do
# systemd. Pede a senha do sudo. Pode rodar de novo, por exemplo para trocar o token.
# Uso: deploy/wsl/instalar-deploy.sh   Guia: deploy/wsl/LEIA.md, seção 3.8.
set -euo pipefail

cd "$(dirname "$0")"
. ./comum.sh
precisa_docker
umask 077

api=${CALL_GITHUB_API:-https://api.github.com}
repo=${CALL_GITHUB_REPO:-ncfcj/call}
estado=${CALL_DEPLOY_ESTADO:-$HOME/.local/state/call}

echo "Cole o token do GitHub (fine-grained, só o repositório $repo, e o ncfcj/nexus se usar o"
echo "Nexus; permissão Deployments: Read and write)"
echo "e aperte Enter. Ele não aparece na tela."
read -rs token
echo
if [[ -z $token ]]; then
    echo "Token vazio: nada mudou." >&2
    exit 1
fi

# O token precisa ler os deployments do repositório.
resposta=$(curl -sS --max-time 20 -w '\n%{http_code}' -H "Authorization: Bearer $token" \
    -H "Accept: application/vnd.github+json" "$api/repos/$repo/deployments?environment=producao&per_page=1")
# A última linha é o código HTTP (do -w); o resto, o JSON.
codigo=${resposta##*$'\n'}
corpo=${resposta%$'\n'*}
if [[ $codigo != 200 ]]; then
    echo "O GitHub recusou o token (HTTP $codigo). Confira o repositório e a permissão." >&2
    exit 1
fi

mkdir -p "$CALL_ENV_DIR"
printf 'GITHUB_TOKEN=%s\n' "$token" >"$CALL_ENV_DIR/github.env"
chmod 600 "$CALL_ENV_DIR/github.env"
unset token
echo "Gravei $CALL_ENV_DIR/github.env."

# Os deployments de antes não são publicados de novo.
mkdir -p "$estado"
python3 -c '
import json, sys
d = json.load(sys.stdin)
print(d[0]["id"] if d else 0)' <<<"$corpo" >"$estado/deploy-ultimo"

repo_dir=$(cd ../.. && pwd)
servico=$(mktemp)
trap 'rm -f "$servico"' EXIT
sed -e "s|__USUARIO__|$USER|" -e "s|__REPO__|$repo_dir|" call-deploy.service >"$servico"
# 644: o systemd reclama de unidade executável (o disco do Windows mostra tudo como executável).
sudo install -m 644 "$servico" /etc/systemd/system/call-deploy.service
sudo install -m 644 call-deploy.timer /etc/systemd/system/call-deploy.timer
sudo systemctl daemon-reload
sudo systemctl enable --now call-deploy.timer
systemctl list-timers call-deploy.timer --no-pager
echo "Deploy pelo GitHub ligado: Actions → Deploy do servidor → Run workflow."
