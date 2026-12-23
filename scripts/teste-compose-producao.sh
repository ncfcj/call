#!/bin/bash
# Testa o compose de produção (deploy/wsl) num projeto à parte, sem tocar no Call de produção:
# outro nome de projeto, de imagem, de porta e de pasta de segredos (falsos), tudo apagado no fim.
# Roda no Ubuntu do PC servidor (ou em qualquer Linux com Docker): bash scripts/teste-compose-producao.sh
# A primeira vez compila a imagem inteira (muitos minutos); o cache serve depois para a produção.
set -uo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
wsl=$raiz/deploy/wsl
tmp=$(mktemp -d)
export COMPOSE_PROJECT_NAME=call-teste CALL_IMAGEM=call-server-teste CALL_PORTA=3999
export CALL_ENV_DIR=$tmp/env
# A chave de leitura do Nexus é a de verdade (o build baixa o repositório privado).
export CALL_NEXUS_SSH=${CALL_NEXUS_SSH:-$HOME/call-env/nexus-deploy}
falhas=0

ok() { echo "  ok    $1"; }
falha() { echo "  FALHA $1"; falhas=$((falhas + 1)); }
confere() { if eval "$2"; then ok "$1"; else falha "$1"; fi; }
saude_ok() { [[ $(curl -fsS --max-time 3 http://127.0.0.1:3999/health) == *'"database":true'* ]]; }
dc() { (cd "$wsl" && docker compose "$@"); }

limpa() {
    echo "Limpando o projeto de teste..."
    (cd "$wsl" && COMPOSE_FILE=compose.yaml docker compose down -v --remove-orphans) >/dev/null 2>&1
    docker image rm "$CALL_IMAGEM:atual" "$CALL_IMAGEM:anterior" >/dev/null 2>&1
    rm -rf "$tmp"
}
trap limpa EXIT

echo "1. instalar.sh sem os valores preenchidos recusa seguir"
# </dev/null: fora de um terminal, o instalar.sh não pergunta nada (o teste-instalar.sh testa as perguntas).
"$wsl/instalar.sh" teste.exemplo.com.br </dev/null >/dev/null 2>&1
rc=$?
confere "sai com código 2" '[[ $rc -eq 2 ]]'
confere "criou call.env e db.env com permissão 600" \
    '[[ $(stat -c %a "$CALL_ENV_DIR/call.env" "$CALL_ENV_DIR/db.env" | sort -u) == 600 ]]'
confere "a pasta dos segredos tem permissão 700" '[[ $(stat -c %a "$CALL_ENV_DIR") == 700 ]]'
confere "o JWT_SECRET foi gerado" 'grep -Eq "^JWT_SECRET=[0-9a-f]{96}$" "$CALL_ENV_DIR/call.env"'
confere "a senha do papel call foi para a DATABASE_URL" \
    'grep -q "^DATABASE_URL=postgres://call:$(sed -n "s/^CALL_DB_PASSWORD=//p" "$CALL_ENV_DIR/db.env")@db:5432/call$" "$CALL_ENV_DIR/call.env"'

echo "2. com valores de teste, instalar.sh sobe tudo"
sed -i -e 's|^SIGNUP_CODE=PREENCHA|SIGNUP_CODE=codigo-de-teste-123456|' "$CALL_ENV_DIR/call.env"
"$wsl/instalar.sh" </dev/null
rc=$?
confere "instalar.sh termina bem" '[[ $rc -eq 0 ]]'
if ((rc)); then
    echo "A instalação falhou; o resto do teste não faz sentido."
    exit 1
fi
confere "/health com o banco ligado" 'saude_ok'

echo "3. o isolamento"
confere "o db não publica porta" '[[ -z $(docker port call-teste-db-1) ]]'
confere "o server só publica no 127.0.0.1" '[[ $(docker port call-teste-server-1) == "3000/tcp -> 127.0.0.1:3999" ]]'
confere "o papel call não é superusuário" \
    '[[ $(dc exec -T db psql -U postgres -tAc "select rolsuper from pg_roles where rolname = '"'call'"'") == f ]]'
confere "o banco call é do papel call" \
    '[[ $(dc exec -T db psql -U postgres -tAc "select pg_get_userbyid(datdba) from pg_database where datname = '"'call'"'") == call ]]'
confere "as migrations rodaram como call" \
    '[[ $(dc exec -T db psql -U postgres -d call -tAc "select count(*) > 0 from _sqlx_migrations") == t ]]'
confere "os logs têm rotação" \
    '[[ $(docker inspect -f "{{.HostConfig.LogConfig.Config}}" call-teste-server-1) == "map[max-file:10 max-size:10m]" ]]'

echo "4. docker compose restart volta sozinho"
dc restart >/dev/null 2>&1
. "$wsl/comum.sh"
confere "/health de novo em até 60 s" 'espera_saude 60'
confere "os dois com restart unless-stopped" \
    '[[ $(docker inspect -f "{{.HostConfig.RestartPolicy.Name}}" call-teste-db-1 call-teste-server-1 | sort -u) == unless-stopped ]]'

echo "5. atualizar.sh com uma imagem quebrada, que já mudou o banco, volta para a anterior"
# O que uma versão nova deixa no banco antes de falhar: uma migration que a anterior não conhece.
dc exec -T db psql -q -U postgres -d call -c "insert into _sqlx_migrations
    (version, description, success, checksum, execution_time) values (99990101000000, 'nova', true, '', 1)"
confere "o banco tem uma migration a mais" \
    '[[ $(dc exec -T db psql -U postgres -d call -tAc "select max(version) from _sqlx_migrations") == 99990101000000 ]]'
boa=$(docker image inspect -f '{{.Id}}' "$CALL_IMAGEM:atual")
cat >"$tmp/quebrada.yaml" <<YAML
services:
  server:
    build:
      context: $tmp
      dockerfile: !reset null
      dockerfile_inline: |
        FROM $CALL_IMAGEM:anterior
        ENTRYPOINT ["/bin/false"]
YAML
COMPOSE_FILE="compose.yaml:$tmp/quebrada.yaml" "$wsl/atualizar.sh" --sem-pull
rc=$?
confere "atualizar.sh sai com erro" '[[ $rc -ne 0 ]]'
confere "a imagem no ar é a anterior" '[[ $(docker inspect -f "{{.Image}}" call-teste-server-1) == "$boa" ]]'
confere "/health responde de novo" 'saude_ok'

echo "6. atualizar.sh com uma imagem boa"
"$wsl/atualizar.sh" --sem-pull >/dev/null
rc=$?
confere "atualizar.sh termina bem" '[[ $rc -eq 0 ]]'
confere "/health com o banco ligado" 'saude_ok'

echo
if ((falhas)); then
    echo "$falhas conferência(s) falharam."
    exit 1
fi
echo "Tudo certo."
