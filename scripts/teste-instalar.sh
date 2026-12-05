#!/bin/bash
# Testa as perguntas do deploy/wsl/instalar.sh (o domínio e os valores do call.env), sem compilar
# nem subir nada (--sem-subir) e numa pasta de segredos falsa, apagada no fim.
# Roda no Ubuntu (ou em qualquer Linux com bash e openssl): bash scripts/teste-instalar.sh
set -uo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
instalar=$raiz/deploy/wsl/instalar.sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
falhas=0

ok() { echo "  ok    $1"; }
falha() { echo "  FALHA $1"; falhas=$((falhas + 1)); }
confere() { if eval "$2"; then ok "$1"; else falha "$1"; fi; }
valor() { sed -n "s/^$1=//p" "$CALL_ENV_DIR/call.env"; }
# Roda o instalar.sh como num terminal, com as respostas no stdin.
responde() { CALL_PERGUNTAR=1 "$instalar" "$@" --sem-subir 2>&1; }

echo "1. pergunta o domínio e cada valor, sem mostrar os segredos"
export CALL_ENV_DIR=$tmp/um
segredo='s3gr3d0|com&barra/e\contra'
saida=$(printf '%s\n' 'não é domínio' 'Call.Exemplo.com.br' 'http://errado' 'wss://meu.livekit.cloud' \
    'APIchave' "$segredo" 'curto' 'codigo-de-cadastro-com-mais-de-16' | responde)
rc=$?
confere "termina bem" '[[ $rc -eq 0 ]]'
confere "recusa um domínio inválido e aceita o próximo, em minúsculas" \
    '[[ $saida == *"Domínio inválido"* && $(valor WEB_ORIGIN) == https://call.exemplo.com.br ]]'
confere "recusa uma URL do LiveKit sem wss://" '[[ $saida == *"Precisa começar com wss://"* && $(valor LIVEKIT_URL) == wss://meu.livekit.cloud ]]'
confere "grava a chave" '[[ $(valor LIVEKIT_API_KEY) == APIchave ]]'
confere "grava o segredo com | & / \\ sem estragar" '[[ $(valor LIVEKIT_API_SECRET) == "$segredo" ]]'
confere "recusa um código curto e grava o próximo" \
    '[[ $saida == *"16 caracteres"* && $(valor SIGNUP_CODE) == codigo-de-cadastro-com-mais-de-16 ]]'
confere "os segredos não aparecem na saída" \
    '[[ $saida != *"$segredo"* && $saida != *codigo-de-cadastro-com-mais-de-16* ]]'
confere "não sobra PREENCHA" '! grep -q "=PREENCHA$" "$CALL_ENV_DIR/call.env"'
confere "call.env e db.env com permissão 600" \
    '[[ $(stat -c %a "$CALL_ENV_DIR/call.env" "$CALL_ENV_DIR/db.env" | sort -u) == 600 ]]'
confere "a DATABASE_URL tem a senha do papel call" \
    '[[ $(valor DATABASE_URL) == "postgres://call:$(sed -n "s/^CALL_DB_PASSWORD=//p" "$CALL_ENV_DIR/db.env")@db:5432/call" ]]'

echo "2. Enter no código gera um e o mostra uma vez"
export CALL_ENV_DIR=$tmp/dois
saida=$(printf '%s\n' 'wss://x.livekit.cloud' 'k' 's' '' | responde call.exemplo.com.br)
rc=$?
codigo=$(valor SIGNUP_CODE)
confere "termina bem, sem perguntar o domínio dado no argumento" '[[ $rc -eq 0 && $saida != *"Endereço do Call"* ]]'
confere "o código gerado tem 32 caracteres hexadecimais" '[[ $codigo =~ ^[0-9a-f]{32}$ ]]'
confere "e aparece na saída, para anotar" '[[ $saida == *"$codigo"* ]]'

echo "3. rodar de novo não pergunta nem muda nada"
antes=$(sha256sum "$CALL_ENV_DIR/call.env" "$CALL_ENV_DIR/db.env")
saida=$(responde </dev/null)
rc=$?
confere "termina bem" '[[ $rc -eq 0 ]]'
confere "os arquivos ficam iguais" '[[ $(sha256sum "$CALL_ENV_DIR/call.env" "$CALL_ENV_DIR/db.env") == "$antes" ]]'

echo "4. fora de um terminal, não pergunta"
export CALL_ENV_DIR=$tmp/tres
saida=$("$instalar" call.exemplo.com.br --sem-subir </dev/null 2>&1)
rc=$?
confere "para com o código 2 e manda preencher à mão" '[[ $rc -eq 2 && $saida == *"nano"* ]]'
export CALL_ENV_DIR=$tmp/quatro
saida=$("$instalar" --sem-subir </dev/null 2>&1)
rc=$?
confere "sem o domínio, mostra o uso e não cria o call.env" \
    '[[ $rc -eq 1 && $saida == *"Uso:"* && ! -e $CALL_ENV_DIR/call.env ]]'

echo
if ((falhas)); then
    echo "$falhas conferência(s) falharam."
    exit 1
fi
echo "Tudo certo."
