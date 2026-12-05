#!/bin/bash
# Testa o LiveKit do compose de produção (issue 12) num projeto à parte, sem tocar no Call de
# produção: sobe o banco e a API com segredos falsos, liga o LiveKit com o livekit.sh, confere o
# webhook chegando ao server e desliga de volta para o "LiveKit Cloud" falso. Tudo é apagado no fim.
# Roda no Ubuntu do PC servidor (ou em qualquer Linux com Docker): bash scripts/teste-livekit.sh
# Não testa a mídia vinda da internet: isso depende do roteador (LEIA.md, seção 6).
set -uo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
wsl=$raiz/deploy/wsl
tmp=$(mktemp -d)
export COMPOSE_PROJECT_NAME=call-teste-lk CALL_IMAGEM=call-server-teste-lk CALL_PORTA=3998
export CALL_LIVEKIT_TCP=17881 CALL_LIVEKIT_UDP=17882
export CALL_ENV_DIR=$tmp/env
lk_cli=livekit/livekit-cli:v2.20.2
falhas=0

ok() { echo "  ok    $1"; }
falha() { echo "  FALHA $1"; falhas=$((falhas + 1)); }
confere() { if eval "$2"; then ok "$1"; else falha "$1"; fi; }
dc() { (cd "$wsl" && COMPOSE_PROFILES=livekit docker compose "$@"); }
valor() { sed -n "s/^$1=//p" "$2" | tail -n 1; }

limpa() {
    echo "Limpando o projeto de teste..."
    dc down -v --remove-orphans >/dev/null 2>&1
    docker image rm "$CALL_IMAGEM:atual" "$CALL_IMAGEM:anterior" >/dev/null 2>&1
    rm -rf "$tmp"
}
trap limpa EXIT

echo "1. o Call sobe com um LiveKit Cloud falso"
"$wsl/instalar.sh" teste.exemplo.com.br </dev/null >/dev/null 2>&1
sed -i -e 's|^LIVEKIT_URL=PREENCHA|LIVEKIT_URL=wss://falso.livekit.cloud|' \
    -e 's|^LIVEKIT_API_KEY=PREENCHA|LIVEKIT_API_KEY=chave-da-nuvem|' \
    -e 's|^LIVEKIT_API_SECRET=PREENCHA|LIVEKIT_API_SECRET=segredo-da-nuvem|' \
    -e 's|^SIGNUP_CODE=PREENCHA|SIGNUP_CODE=codigo-de-teste-123456|' \
    -e 's|^RUST_LOG=.*|RUST_LOG=call_server=debug,tower_http=info|' "$CALL_ENV_DIR/call.env"
cp "$CALL_ENV_DIR/call.env" "$tmp/call.env.antes"
"$wsl/instalar.sh" </dev/null >/dev/null 2>&1
rc=$?
confere "instalar.sh termina bem" '[[ $rc -eq 0 ]]'
if ((rc)); then
    echo "A instalação falhou; o resto do teste não faz sentido."
    exit 1
fi
confere "sem livekit.env, o LiveKit fica de fora" '[[ -z $(dc ps -q livekit) ]]'

echo "2. livekit.sh ligar"
"$wsl/livekit.sh" ligar >"$tmp/ligar.log" 2>&1
rc=$?
confere "termina bem" '[[ $rc -eq 0 ]]'
((rc)) && cat "$tmp/ligar.log"
chave=$(valor LIVEKIT_API_KEY "$CALL_ENV_DIR/livekit.env")
segredo=$(valor LIVEKIT_API_SECRET "$CALL_ENV_DIR/livekit.env")
confere "livekit.env com permissão 600" '[[ $(stat -c %a "$CALL_ENV_DIR/livekit.env") == 600 ]]'
confere "chave e segredo gerados" '[[ $chave =~ ^API[0-9a-f]{12}$ && $segredo =~ ^[0-9a-f]{64}$ ]]'
confere "o LiveKit Cloud guardado, com permissão 600" \
    '[[ $(valor LIVEKIT_URL "$CALL_ENV_DIR/livekit-cloud.env") == wss://falso.livekit.cloud && $(stat -c %a "$CALL_ENV_DIR/livekit-cloud.env") == 600 ]]'
confere "o call.env aponta para wss://livekit.teste.exemplo.com.br" \
    '[[ $(valor LIVEKIT_URL "$CALL_ENV_DIR/call.env") == wss://livekit.teste.exemplo.com.br ]]'
confere "o call.env tem as chaves do livekit.env" \
    '[[ $(valor LIVEKIT_API_KEY "$CALL_ENV_DIR/call.env") == "$chave" && $(valor LIVEKIT_API_SECRET "$CALL_ENV_DIR/call.env") == "$segredo" ]]'
confere "o call.env continua com permissão 600" '[[ $(stat -c %a "$CALL_ENV_DIR/call.env") == 600 ]]'
confere "o server, recriado, lê a URL nova" \
    '[[ $(docker exec call-teste-lk-server-1 printenv LIVEKIT_URL) == wss://livekit.teste.exemplo.com.br ]]'
confere "o /health responde" '[[ $(curl -fsS --max-time 3 http://127.0.0.1:3998/health) == *"\"database\":true"* ]]'
confere "o LiveKit está saudável" \
    '[[ $(docker inspect -f "{{.State.Health.Status}}" call-teste-lk-livekit-1) == healthy ]]'
portas=$(docker port call-teste-lk-livekit-1 | sort)
confere "publica só a mídia: 7881/tcp e 7882/udp, não a 7880" \
    '[[ $portas == *"7881/tcp -> 0.0.0.0:17881"* && $portas == *"7882/udp -> 0.0.0.0:17882"* && $portas != *7880* ]]'
confere "o LiveKit não recebe o call.env (sem JWT_SECRET nem DATABASE_URL)" \
    '! docker exec call-teste-lk-livekit-1 printenv JWT_SECRET >/dev/null && ! docker exec call-teste-lk-livekit-1 printenv DATABASE_URL >/dev/null'
confere "o LiveKit achou o IP público (use_external_ip)" \
    'dc logs livekit 2>&1 | grep -Eq "nodeIP\"?[:=] ?\"?[0-9]"'

echo "3. o webhook do LiveKit chega ao server, assinado"
sala=$(cat /proc/sys/kernel/random/uuid)
docker run --rm --network call-teste-lk_default "$lk_cli" room create \
    --url http://livekit:7880 --api-key "$chave" --api-secret "$segredo" "$sala" >/dev/null 2>&1
confere "lk room create funciona com as chaves geradas" '[[ $? -eq 0 ]]'
chegou=
for _ in $(seq 15); do
    if dc logs server 2>&1 | grep "webhook do LiveKit" | grep -q "$sala"; then chegou=sim; break; fi
    sleep 1
done
confere "o server aceitou o room_started da sala nova" '[[ -n $chegou ]]'
confere "nenhum 401 no /livekit/webhook" '! dc logs server 2>&1 | grep "/livekit/webhook" | grep -q 401'

echo "4. livekit.sh estado"
"$wsl/livekit.sh" estado >"$tmp/estado.log" 2>&1
confere "mostra ligado e a URL" \
    'grep -q "ligado" "$tmp/estado.log" && grep -q "wss://livekit.teste.exemplo.com.br" "$tmp/estado.log"'

echo "5. livekit.sh desligar"
"$wsl/livekit.sh" desligar >"$tmp/desligar.log" 2>&1
rc=$?
confere "termina bem" '[[ $rc -eq 0 ]]'
((rc)) && cat "$tmp/desligar.log"
confere "o call.env voltou a ser o de antes" 'cmp -s "$tmp/call.env.antes" "$CALL_ENV_DIR/call.env"'
confere "o LiveKit saiu" '[[ -z $(dc ps -aq livekit) ]]'
confere "as chaves ficaram guardadas" '[[ -f $CALL_ENV_DIR/livekit.env.desligado && ! -f $CALL_ENV_DIR/livekit.env ]]'
confere "o server, recriado, voltou à nuvem" \
    '[[ $(docker exec call-teste-lk-server-1 printenv LIVEKIT_URL) == wss://falso.livekit.cloud ]]'
confere "o /health responde" '[[ $(curl -fsS --max-time 3 http://127.0.0.1:3998/health) == *"\"database\":true"* ]]'
confere "o comum.sh não liga o perfil sem livekit.env" \
    '[[ -z $(bash -c ". \"$wsl/comum.sh\"; echo \${COMPOSE_PROFILES:-}") ]]'

echo "6. ligar de novo usa as mesmas chaves"
"$wsl/livekit.sh" ligar >/dev/null 2>&1
confere "termina bem com a mesma chave" \
    '[[ $? -eq 0 && $(valor LIVEKIT_API_KEY "$CALL_ENV_DIR/call.env") == "$chave" ]]'
confere "o comum.sh liga o perfil com livekit.env" \
    '[[ $(bash -c ". \"$wsl/comum.sh\"; echo \${COMPOSE_PROFILES:-}") == livekit ]]'

echo
if ((falhas)); then
    echo "$falhas verificação(ões) falharam."
    exit 1
fi
echo "Tudo certo."
