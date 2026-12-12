# Funções do instalar.sh e do atualizar.sh. Não rode sozinho: é carregado por eles.

# Onde ficam os segredos e em que porta o /health responde.
CALL_ENV_DIR=${CALL_ENV_DIR:-$HOME/call-env}
CALL_PORTA=${CALL_PORTA:-3000}
CALL_IMAGEM=${CALL_IMAGEM:-call-server}
export CALL_ENV_DIR CALL_PORTA CALL_IMAGEM

saude() {
    curl -fsS --max-time 3 "http://127.0.0.1:$CALL_PORTA/health" 2>/dev/null
}

# Espera o /health responder com o banco ligado, por até $1 segundos.
espera_saude() {
    local fim=$((SECONDS + $1))
    while ((SECONDS < fim)); do
        [[ $(saude) == *'"database":true'* ]] && return 0
        sleep 2
    done
    return 1
}

precisa_docker() {
    if ! docker info >/dev/null 2>&1; then
        echo "O Docker não responde. Confira a seção 2 do deploy/wsl/LEIA.md." >&2
        exit 1
    fi
}

# Os serviços opcionais entram quando o arquivo de segredos deles existe: o túnel com o
# tunnel.env (issue 05), o LiveKit com o livekit.env (livekit.sh, issue 12), o Nexus com o
# nexus.env (nexus.sh).
perfis=()
[[ -f $CALL_ENV_DIR/tunnel.env ]] && perfis+=(tunel)
[[ -f $CALL_ENV_DIR/livekit.env ]] && perfis+=(livekit)
[[ -f $CALL_ENV_DIR/nexus.env ]] && perfis+=(nexus)
[[ -f $CALL_ENV_DIR/portainer.ligado ]] && perfis+=(portainer)
if ((${#perfis[@]})); then
    COMPOSE_PROFILES=$(IFS=,; echo "${perfis[*]}")
    export COMPOSE_PROFILES
fi
unset perfis
