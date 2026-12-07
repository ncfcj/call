#!/usr/bin/env bash
# Roda no Ubuntu do WSL o que o job `lint` da CI roda no Linux (fmt e clippy do workspace, com
# -D warnings) e os testes do desktop, no commit atual do checkout do Windows. Serve para ver
# um erro só do Linux antes de esperar a CI.
#
# Uso, no PowerShell:
#   wsl bash /mnt/c/projetos/Call/scripts/conferir-linux.sh
#
# Trabalha numa cópia em ~/call-linux (compilar em /mnt/c é muito lento) e compila em
# ~/.cargo-target/call-linux. Na primeira vez instala o Rust e os pacotes do apt (pede a senha
# do sudo) e compila o libwebrtc: demora.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
copia="$HOME/call-linux"
export CARGO_TARGET_DIR="$HOME/.cargo-target/call-linux"

if ! dpkg -s libglib2.0-dev libasound2-dev build-essential pkg-config git >/dev/null 2>&1; then
    echo "== Pacotes do apt (os mesmos da CI)"
    sudo apt-get update
    sudo apt-get install -y --no-install-recommends \
        build-essential pkg-config git curl ca-certificates libglib2.0-dev libasound2-dev
fi

if ! command -v cargo >/dev/null 2>&1 && [[ ! -x $HOME/.cargo/bin/cargo ]]; then
    echo "== Rust (rustup, stable)"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
export PATH="$HOME/.cargo/bin:$PATH"
rustup component add clippy rustfmt >/dev/null

# O repositório em /mnt/c é de outro dono para o Linux: sem isto, o git recusa.
git() { command git -c safe.directory='*' "$@"; }

commit=$(git -C "$repo" rev-parse HEAD)
echo "== Cópia em $copia, no commit ${commit:0:7} ($(git -C "$repo" branch --show-current))"
if [[ ! -d $copia/.git ]]; then
    git clone -q "$repo" "$copia"
fi
git -C "$copia" fetch -q "$repo" "$commit"
git -C "$copia" checkout -q --force "$commit"
# O que ainda não foi commitado no Windows também entra.
pendente=$(mktemp)
git -C "$repo" diff HEAD --binary >"$pendente"
if [[ -s $pendente ]]; then
    git -C "$copia" apply "$pendente"
fi
rm -f "$pendente"
cd "$copia"

falhas=0
passo() {
    echo
    echo "== $1"
    shift
    if "$@"; then echo "OK"; else echo "FALHOU"; falhas=$((falhas + 1)); fi
}

passo "cargo fmt --check" cargo fmt --all --check
passo "clippy do workspace (como a CI)" cargo clippy --workspace --all-targets -- -D warnings
passo "testes do desktop" cargo test -q -p call-desktop

echo
if ((falhas > 0)); then
    echo "$falhas passo(s) falharam no Linux."
    exit 1
fi
echo "Tudo certo no Linux."
