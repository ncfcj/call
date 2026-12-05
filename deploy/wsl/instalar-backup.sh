#!/bin/bash
# Liga o backup diário do banco: cria a pasta dos dumps num disco do Windows, o ~/call-env/backup.env
# e o timer do systemd, e faz o primeiro backup. Pede a senha do sudo.
# Uso: deploy/wsl/instalar-backup.sh [pasta]   (padrão /mnt/d/call-backups)
# Pode rodar de novo, por exemplo para trocar a pasta. Guia: deploy/wsl/LEIA.md, seção 4.
set -euo pipefail

cd "$(dirname "$0")"
. ./comum.sh
precisa_docker

pasta=${1:-/mnt/d/call-backups}
pasta=${pasta%/}
# Fora do disco virtual do WSL: reinstalar a distro apaga o que está nele.
if [[ ! $pasta =~ ^/mnt/[a-z]/.+ ]]; then
    echo "A pasta precisa ficar num disco do Windows, em /mnt/<letra>/... (ex.: /mnt/d/call-backups)." >&2
    exit 1
fi
if [[ ! -d ${pasta:0:6} ]]; then
    echo "O disco ${pasta:0:6} não aparece no Ubuntu. Confira a letra no Windows." >&2
    exit 1
fi
mkdir -p "$pasta"

umask 077
mkdir -p "$CALL_ENV_DIR"
if [[ -f $CALL_ENV_DIR/backup.env ]]; then
    sed -i "s|^CALL_BACKUP_DIR=.*|CALL_BACKUP_DIR=$pasta|" "$CALL_ENV_DIR/backup.env"
else
    {
        echo "# Configuração do deploy/wsl/backup.sh. Guia: deploy/wsl/LEIA.md, seção 4."
        echo "CALL_BACKUP_DIR=$pasta"
        echo "# O ping do monitor a cada backup bem feito (issue 07): tire o # e cole a URL."
        echo "# CALL_BACKUP_PING_URL="
    } >"$CALL_ENV_DIR/backup.env"
fi
chmod 600 "$CALL_ENV_DIR/backup.env"

repo=$(cd ../.. && pwd)
servico=$(mktemp)
trap 'rm -f "$servico"' EXIT
sed -e "s|__USUARIO__|$USER|" -e "s|__REPO__|$repo|" call-backup.service >"$servico"
# 644: o systemd reclama de unidade executável (o disco do Windows mostra tudo como executável).
sudo install -m 644 "$servico" /etc/systemd/system/call-backup.service
sudo install -m 644 call-backup.timer /etc/systemd/system/call-backup.timer
sudo systemctl daemon-reload
sudo systemctl enable --now call-backup.timer

echo "Fazendo o primeiro backup..."
if ! sudo systemctl start call-backup.service; then
    journalctl -u call-backup -n 20 --no-pager -o cat >&2
    echo "O primeiro backup falhou (o log está acima)." >&2
    exit 1
fi
journalctl -u call-backup -n 3 --no-pager -o cat
systemctl list-timers call-backup.timer --no-pager
echo "Backup ligado: um por dia em $pasta."
