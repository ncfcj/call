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

# A imagem do Nexus que está no ar: o último deploy (nexus.sh atualizar) a grava em nexus-imagem.
# Sem ela, a "main" do ghcr.
if [[ -z ${CALL_NEXUS_IMAGEM:-} && -f $CALL_ENV_DIR/nexus-imagem ]]; then
    CALL_NEXUS_IMAGEM=$(<"$CALL_ENV_DIR/nexus-imagem")
fi
CALL_NEXUS_IMAGEM=${CALL_NEXUS_IMAGEM:-ghcr.io/ncfcj/nexus-sfu:main}
export CALL_NEXUS_IMAGEM

# Os IPs do PC na rede de casa (com o WSL espelhado, os mesmos do Windows), anunciados pelo Nexus
# junto com o do contêiner. Só os de rede privada 192.168.x e 10.x: os 172.x são do Docker.
if [[ -z ${CALL_NEXUS_IPS_LOCAIS:-} ]]; then
    CALL_NEXUS_IPS_LOCAIS=interfaces
    for ip in $(hostname -I 2>/dev/null); do
        [[ $ip == 192.168.* || $ip == 10.* ]] && CALL_NEXUS_IPS_LOCAIS+=",$ip"
    done
fi
export CALL_NEXUS_IPS_LOCAIS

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
