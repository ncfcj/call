#!/usr/bin/env bash
# Instala um runner do GitHub Actions no Ubuntu do WSL do servidor, para UM repositório.
# Rode uma vez por repositório (cada um tem o seu token):
#   ~/call/deploy/runner/instalar-linux.sh ncfcj/call
#   ~/call/deploy/runner/instalar-linux.sh ncfcj/nexus
# Rodar de novo atualiza os pacotes e registra o runner outra vez (--replace). Veja LEIA.md.
set -euo pipefail

repo=${1:?"uso: instalar-linux.sh dono/repositorio (ex.: ncfcj/call)"}
curto=${repo#*/}
usuario=gh-runner
nome="casa-linux-$curto"
dir="/opt/actions-runner/$curto"

echo "== 1/5 Pacotes que os jobs usam (nos runners do GitHub eles já vêm prontos)"
sudo apt-get update
sudo apt-get install -y --no-install-recommends build-essential pkg-config cmake clang nasm \
    libssl-dev libglib2.0-dev libasound2-dev git gh curl jq unzip ca-certificates
# O lint do Call tem um passo em PowerShell (scripts/notas-da-versao.ps1).
if ! command -v pwsh >/dev/null; then
    . /etc/os-release
    curl -fsSL "https://packages.microsoft.com/config/ubuntu/$VERSION_ID/packages-microsoft-prod.deb" -o /tmp/ms-prod.deb
    sudo dpkg -i /tmp/ms-prod.deb
    sudo apt-get update
    sudo apt-get install -y powershell
fi

echo "== 2/5 Usuário $usuario (sem sudo; no grupo docker para os jobs com contêiner)"
if ! id "$usuario" >/dev/null 2>&1; then
    sudo useradd --create-home --shell /bin/bash "$usuario"
fi
sudo usermod -aG docker "$usuario"

echo "== 3/5 Rust do $usuario"
sudo -iu "$usuario" bash -c 'command -v rustup >/dev/null 2>&1 ||
    curl --proto =https --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal'

echo "== 4/5 Runner em $dir"
sudo mkdir -p "$dir"
sudo chown "$usuario:" "$dir"
if [[ ! -f $dir/config.sh ]]; then
    versao=$(curl -fsSL https://api.github.com/repos/actions/runner/releases/latest | jq -r .tag_name)
    versao=${versao#v}
    sudo -u "$usuario" bash -c "cd '$dir' && curl -fsSL \
        https://github.com/actions/runner/releases/download/v$versao/actions-runner-linux-x64-$versao.tar.gz | tar xz"
fi
# Já registrado antes: tira o serviço e a configuração local; o --replace troca o do GitHub.
if [[ -f $dir/.runner ]]; then
    if [[ -f $dir/.service ]]; then
        (cd "$dir" && sudo ./svc.sh stop && sudo ./svc.sh uninstall) || true
    fi
    sudo rm -f "$dir/.runner" "$dir/.credentials" "$dir/.credentials_rsaparams" "$dir/.service"
fi
echo "Token de registro: github.com/$repo → Settings → Actions → Runners → New self-hosted runner"
echo "(a linha \"--token XXXX\" do passo Configure; vale 1 hora)."
read -rsp "Token: " token
echo
# Login shell (-i): o PATH gravado no .path do runner já inclui o ~/.cargo/bin.
sudo -iu "$usuario" bash -c "cd '$dir' && ./config.sh --unattended --replace \
    --url 'https://github.com/$repo' --token '$token' --name '$nome' --labels casa --work _work"

echo "== 5/5 Serviço do systemd, com prioridade baixa (o Call e o Nexus no ar vêm primeiro)"
cd "$dir"
sudo ./svc.sh install "$usuario"
unidade=$(cat .service)
sudo mkdir -p "/etc/systemd/system/$unidade.d"
# OOMScoreAdjust: se faltar memória na VM, o Linux mata a compilação antes do banco.
printf '[Service]\nNice=10\nCPUWeight=20\nIOWeight=20\nOOMScoreAdjust=500\n' |
    sudo tee "/etc/systemd/system/$unidade.d/prioridade.conf" >/dev/null
sudo systemctl daemon-reload
sudo ./svc.sh start
systemctl --no-pager --lines 0 status "$unidade"
echo "Pronto: $nome deve aparecer como Idle em github.com/$repo/settings/actions/runners."
