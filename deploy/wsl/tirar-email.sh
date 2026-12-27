#!/bin/bash
# Tira o e-mail de uma conta do Call e encerra as sessões dela, para quem perdeu o acesso ao e-mail.
# Uso: deploy/wsl/tirar-email.sh <login>
# Na próxima entrada, a senha basta, e o app pede um e-mail novo.
# Guia: deploy/wsl/LEIA.md, seção 3.13.
set -euo pipefail

cd "$(dirname "$0")"
. ./comum.sh

if (($# != 1)); then
    echo "Uso: $0 <login>" >&2
    exit 1
fi
precisa_docker

# O login vai como variável do psql (:'login'), nunca colado no SQL.
tirado=$(docker compose exec -T db psql -U postgres -d call -v ON_ERROR_STOP=1 -v login="$1" -qtA <<'SQL'
WITH conta AS (
    UPDATE users SET email = NULL WHERE login = lower(:'login') RETURNING id
), sessoes AS (
    UPDATE refresh_tokens SET revoked_at = now()
    WHERE user_id IN (SELECT id FROM conta) AND revoked_at IS NULL
), codigos AS (
    DELETE FROM email_codes WHERE user_id IN (SELECT id FROM conta)
)
SELECT count(*) FROM conta;
SQL
)
if [[ $tirado != 1 ]]; then
    echo "Não há conta com esse login. É o nome de entrar, não o @." >&2
    exit 1
fi
echo "Pronto: a conta está sem e-mail, e os aparelhos dela saem em até 15 minutos."
