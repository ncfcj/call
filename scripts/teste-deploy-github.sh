#!/bin/bash
# Testa o deploy-github.sh com um GitHub de mentira (um servidor HTTP local em Python) e um
# atualizar.sh de mentira: nada do Docker nem do Call de verdade é tocado.
# Roda no Ubuntu do PC servidor (ou em qualquer Linux com python3): bash scripts/teste-deploy-github.sh
set -uo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
porta=18765
export CALL_ENV_DIR=$tmp/env CALL_DEPLOY_ESTADO=$tmp/estado
export CALL_GITHUB_API=http://127.0.0.1:$porta CALL_GITHUB_REPO=dono/repo
export CALL_ATUALIZAR=$tmp/atualizar.sh
falhas=0

ok() { echo "  ok    $1"; }
falha() { echo "  FALHA $1"; falhas=$((falhas + 1)); }
confere() { if eval "$2"; then ok "$1"; else falha "$1"; fi; }

# O GitHub de mentira: GET devolve deployments.json, POST de status vai para statuses.log, e o
# header de autorização de cada chamada vai para auth.log.
cat >"$tmp/github.py" <<'PY'
import http.server, sys, os
pasta = sys.argv[2]
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def _auth(self):
        with open(os.path.join(pasta, "auth.log"), "a") as f:
            f.write(self.headers.get("Authorization", "") + "\n")
    def do_GET(self):
        self._auth()
        if "environment=producao" not in self.path:
            self.send_response(400); self.end_headers(); return
        corpo = open(os.path.join(pasta, "deployments.json"), "rb").read()
        self.send_response(200); self.send_header("Content-Type", "application/json")
        self.end_headers(); self.wfile.write(corpo)
    def do_POST(self):
        self._auth()
        n = int(self.headers.get("Content-Length", 0))
        with open(os.path.join(pasta, "statuses.log"), "a") as f:
            f.write(self.path + " " + self.rfile.read(n).decode() + "\n")
        self.send_response(201); self.end_headers(); self.wfile.write(b"{}")
http.server.HTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
PY
echo "[]" >"$tmp/deployments.json"
python3 "$tmp/github.py" "$porta" "$tmp" 2>/dev/null &
github_pid=$!

# O atualizar.sh de mentira: anota o commit pedido e falha se o arquivo "quebra" existir.
cat >"$CALL_ATUALIZAR" <<SH
#!/bin/bash
echo "\$*" >>"$tmp/atualizar.log"
[[ ! -f $tmp/quebra ]]
SH
chmod +x "$CALL_ATUALIZAR"

limpa() { kill "$github_pid" 2>/dev/null; rm -rf "$tmp"; }
trap limpa EXIT
for _ in $(seq 50); do curl -fs "$CALL_GITHUB_API/x?environment=producao" >/dev/null 2>&1 && break; sleep 0.1; done

deploy() { "$raiz/deploy/wsl/deploy-github.sh" >"$tmp/saida.log" 2>&1; }
deployments() { echo "$1" >"$tmp/deployments.json"; }
statuses() { cat "$tmp/statuses.log" 2>/dev/null; }

mkdir -m 700 "$CALL_ENV_DIR"
deployments '[]'

echo "1. sem token, recusa"
deploy
confere "sai com erro e explica" '[[ $? -ne 0 ]] && grep -q "GITHUB_TOKEN" "$tmp/saida.log"'
echo "GITHUB_TOKEN=token-de-teste" >"$CALL_ENV_DIR/github.env"

echo "2. sem deployment, não faz nada"
deploy
confere "termina bem" '[[ $? -eq 0 ]]'
confere "não chamou o atualizar.sh" '[[ ! -f $tmp/atualizar.log ]]'
confere "mandou o token" 'grep -qx "Bearer token-de-teste" "$tmp/auth.log"'

echo "3. um deployment novo é publicado"
deployments '[{"id": 101, "sha": "aaaaaaa1111111111111111111111111111111111"}]'
deploy
confere "termina bem" '[[ $? -eq 0 ]]'
confere "atualizar.sh --ref no commit do deployment" \
    '[[ $(cat "$tmp/atualizar.log") == "--ref aaaaaaa1111111111111111111111111111111111" ]]'
confere "status in_progress e depois success" \
    '[[ $(statuses | grep -c "/deployments/101/statuses") -eq 2 ]] && statuses | sed -n 1p | grep -q "\"state\": \"in_progress\"" && statuses | sed -n 2p | grep -q "\"state\": \"success\""'
confere "guardou o deployment como feito" '[[ $(cat "$CALL_DEPLOY_ESTADO/deploy-ultimo") == 101 ]]'

echo "4. o mesmo deployment não roda de novo"
deploy
confere "uma chamada só ao atualizar.sh" '[[ $(wc -l <"$tmp/atualizar.log") -eq 1 ]]'

echo "5. um deployment que falha"
touch "$tmp/quebra"
deployments '[{"id": 102, "sha": "bbbbbbb2222222222222222222222222222222222"}]'
deploy
confere "sai com erro" '[[ $? -ne 0 ]]'
confere "status failure, sem nada do log" \
    'statuses | grep "/deployments/102/" | tail -n 1 | grep -q "\"state\": \"failure\""'
confere "não repete a falha no minuto seguinte" \
    'deploy; [[ $(grep -c bbbbbbb "$tmp/atualizar.log") -eq 1 ]]'
rm "$tmp/quebra"

echo "6. um deployment mais antigo que o último feito é ignorado"
deployments '[{"id": 99, "sha": "ccccccc3333333333333333333333333333333333"}]'
deploy
confere "não chamou o atualizar.sh" '! grep -q ccccccc "$tmp/atualizar.log"'

echo "7. dois ao mesmo tempo: o segundo sai sem fazer nada"
deployments '[{"id": 103, "sha": "ddddddd4444444444444444444444444444444444"}]'
(exec 9>"$CALL_DEPLOY_ESTADO/deploy.lock" && flock 9 && sleep 3) &
trava=$!
sleep 0.5
deploy
confere "com o lock ocupado, não publicou" '[[ $? -eq 0 ]] && ! grep -q ddddddd "$tmp/atualizar.log"'
wait "$trava"
deploy
confere "livre o lock, publica" 'grep -q ddddddd "$tmp/atualizar.log"'

echo
if ((falhas)); then
    echo "$falhas verificação(ões) falharam."
    exit 1
fi
echo "Tudo certo."
