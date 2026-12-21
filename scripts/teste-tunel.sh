#!/bin/bash
# Testa o serviço cloudflared do compose de produção (issue 05) sem um túnel de verdade: o perfil
# ligado pelo tunnel.env, o token entregue só a ele, e o cloudflared lendo o token. O túnel no ar
# se confere de fora, em https://teste.<domínio>/health (deploy/wsl/LEIA.md, seção 3.7).
# Roda no Ubuntu do PC servidor (ou em qualquer Linux com Docker): bash scripts/teste-tunel.sh
set -uo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
wsl=$raiz/deploy/wsl
tmp=$(mktemp -d)
export COMPOSE_PROJECT_NAME=call-teste-tunel CALL_ENV_DIR=$tmp/env
falhas=0

ok() { echo "  ok    $1"; }
falha() { echo "  FALHA $1"; falhas=$((falhas + 1)); }
confere() { if eval "$2"; then ok "$1"; else falha "$1"; fi; }
# O compose como o instalar.sh e o atualizar.sh o veem: com os perfis do comum.sh.
servicos() { (cd "$wsl" && . ./comum.sh && docker compose config --services 2>/dev/null | sort | tr '\n' ' '); }

limpa() {
    (cd "$wsl" && COMPOSE_PROFILES=tunel docker compose down -v --remove-orphans) >/dev/null 2>&1
    rm -rf "$tmp"
}
trap limpa EXIT

mkdir -m 700 "$CALL_ENV_DIR"
touch "$CALL_ENV_DIR/db.env" "$CALL_ENV_DIR/call.env"

echo "1. sem tunnel.env, o túnel fica de fora"
confere "só db e server" '[[ $(servicos) == "db server " ]]'

echo "2. com tunnel.env, o túnel entra"
(umask 077 && echo "TUNNEL_TOKEN=token-falso-de-teste" >"$CALL_ENV_DIR/tunnel.env")
confere "cloudflared, db e server" '[[ $(servicos) == "cloudflared db server " ]]'
config=$(cd "$wsl" && . ./comum.sh && docker compose config cloudflared 2>/dev/null)
confere "o cloudflared recebe o token" 'grep -q "TUNNEL_TOKEN: token-falso-de-teste" <<<"$config"'
confere "o cloudflared não recebe o call.env" '! grep -qE "DATABASE_URL|JWT_SECRET" <<<"$config"'
confere "o server não recebe o token" \
    '! (cd "$wsl" && . ./comum.sh && docker compose config server 2>/dev/null) | grep -q TUNNEL_TOKEN'
confere "o cloudflared não publica porta" '! grep -q "published" <<<"$config"'

echo "3. o cloudflared lê o token e recusa um falso"
saida=$(cd "$wsl" && COMPOSE_PROFILES=tunel timeout 60 docker compose run --rm --no-deps cloudflared 2>&1)
confere "reclama do token, sem pedir login" \
    'grep -qi "token" <<<"$saida" && ! grep -qi "cert.pem" <<<"$saida"'

echo "4. com tunnel.env e nexus.env, os dois perfis (o Nexus com o painel)"
touch "$CALL_ENV_DIR/nexus.env"
confere "cloudflared, db, grafana, nexus, prometheus e server" \
    '[[ $(servicos) == "cloudflared db grafana nexus prometheus server " ]]'

echo
if ((falhas)); then
    echo "$falhas verificação(ões) falharam."
    printf '%s\n' "$saida" | tail -5
    exit 1
fi
echo "Tudo certo."
