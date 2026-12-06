#!/bin/bash
# Testa o LiveKit do compose de produção (issue 12) num projeto à parte, sem tocar no Call de
# produção: sobe o banco e a API com segredos falsos, liga o LiveKit com o livekit.sh, confere o
# webhook chegando ao server, o painel (Prometheus e Grafana) e o livekit.sh salas. Tudo é apagado
# no fim.
# Roda no Ubuntu do PC servidor (ou em qualquer Linux com Docker): bash scripts/teste-livekit.sh
# Não testa a mídia vinda da internet: isso depende do roteador (LEIA.md, seção 6).
set -uo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
wsl=$raiz/deploy/wsl
tmp=$(mktemp -d)
export COMPOSE_PROJECT_NAME=call-teste-lk CALL_IMAGEM=call-server-teste-lk CALL_PORTA=3998
export CALL_LIVEKIT_TCP=17881 CALL_LIVEKIT_UDP=17882 CALL_GRAFANA_PORTA=13001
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

echo "1. o Call sobe com um LiveKit falso no call.env"
"$wsl/instalar.sh" teste.exemplo.com.br </dev/null >/dev/null 2>&1
sed -i -e 's|^LIVEKIT_URL=PREENCHA|LIVEKIT_URL=wss://falso.livekit.cloud|' \
    -e 's|^LIVEKIT_API_KEY=PREENCHA|LIVEKIT_API_KEY=chave-da-nuvem|' \
    -e 's|^LIVEKIT_API_SECRET=PREENCHA|LIVEKIT_API_SECRET=segredo-da-nuvem|' \
    -e 's|^SIGNUP_CODE=PREENCHA|SIGNUP_CODE=codigo-de-teste-123456|' \
    -e 's|^RUST_LOG=.*|RUST_LOG=call_server=debug,tower_http=info|' "$CALL_ENV_DIR/call.env"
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
confere "mostra o LiveKit no ar e a URL" \
    'grep -q "livekit: Up" "$tmp/estado.log" && grep -q "wss://livekit.teste.exemplo.com.br" "$tmp/estado.log"'

echo "5. o painel: Prometheus lê o LiveKit, Grafana mostra"
alvo=
for _ in $(seq 30); do
    alvo=$(dc exec -T prometheus wget -qO- "http://127.0.0.1:9090/api/v1/query?query=up%7Bjob%3D%22livekit%22%7D" 2>/dev/null)
    [[ $alvo == *'"value":['*',"1"]'* ]] && break
    sleep 2
done
confere "o Prometheus vê o LiveKit no ar (up=1)" '[[ $alvo == *'"'"'"value":['"'"'*'"'"',"1"]'"'"'* ]]'
confere "o Prometheus não sai da rede do compose" '[[ -z $(docker port call-teste-lk-prometheus-1) ]]'
confere "o Grafana publica só a 3000, na porta escolhida"     '[[ $(docker port call-teste-lk-grafana-1 | sort -u) == "3000/tcp -> 0.0.0.0:13001"*"3000/tcp -> [::]:13001" ]]'
painel=
for _ in $(seq 30); do
    painel=$(curl -fsS --max-time 3 "http://127.0.0.1:13001/api/dashboards/uid/call-livekit" 2>/dev/null) && break
    sleep 2
done
confere "o painel da voz está no Grafana, sem login" '[[ $painel == *"Call — voz (LiveKit)"* ]]'
papel=$(curl -fsS --max-time 5 http://127.0.0.1:13001/api/user 2>/dev/null)
confere "quem entra sem login só vê (Viewer)" '[[ $papel == *'"'"'"orgRole":"Viewer"'"'"'* || $(curl -s -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: application/json" -d "{\"dashboard\":{\"title\":\"x\"}}" http://127.0.0.1:13001/api/dashboards/db) == 403 ]]'
fonte=$(curl -fsS --max-time 10 "http://127.0.0.1:13001/api/datasources/uid/prometheus/health" 2>/dev/null)
confere "a fonte Prometheus do Grafana funciona" '[[ $fonte == *'"'"'"status":"OK"'"'"'* ]]'
confere "sem login, não dá para administrar o Grafana"     '[[ $(curl -s -o /dev/null -w "%{http_code}" http://127.0.0.1:13001/api/admin/settings) == 40[13] ]]'

echo "6. livekit.sh salas e ligar de novo"
"$wsl/livekit.sh" salas >"$tmp/salas.log" 2>&1
confere "salas lista a sala criada" '[[ $? -eq 0 ]] && grep -q "$sala" "$tmp/salas.log"'
grep -q "$sala" "$tmp/salas.log" || cat "$tmp/salas.log"
"$wsl/livekit.sh" ligar >/dev/null 2>&1
confere "termina bem com a mesma chave"     '[[ $? -eq 0 && $(valor LIVEKIT_API_KEY "$CALL_ENV_DIR/call.env") == "$chave" ]]'
confere "o comum.sh liga o perfil com livekit.env"     '[[ $(bash -c ". \"$wsl/comum.sh\"; echo \${COMPOSE_PROFILES:-}") == livekit ]]'

echo
if ((falhas)); then
    echo "$falhas verificação(ões) falharam."
    exit 1
fi
echo "Tudo certo."
