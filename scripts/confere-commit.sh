#!/bin/bash
# Confere se a release do Windows pode sair: a tag da versão ainda não existe e o check ci-ok do
# commit passou. O release.yml chama as duas partes em separado: "tag" antes de compilar e "ci"
# antes de publicar. A CI da main ainda pode estar rodando quando a release começa, e a compilação
# aproveita a espera. Precisa do gh, com GH_TOKEN e GITHUB_REPOSITORY no ambiente.
#
#   scripts/confere-commit.sh tag <vX.Y.Z>
#   scripts/confere-commit.sh ci <sha>
set -euo pipefail

uso="use: confere-commit.sh tag <vX.Y.Z> | ci <sha>"
parte=${1:?$uso}
alvo=${2:?$uso}
# Quanto esperar pela CI, em segundos, e o intervalo entre as consultas.
espera=${CALL_ESPERA_CI:-1800}
intervalo=${CALL_INTERVALO_CI:-20}

erro() {
  echo "::error::$1"
  exit 1
}

case $parte in
  tag)
    [[ $alvo =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || erro "Versão inválida: $alvo."
    # Com a tag já no repositório, o gh publicaria a release no commit antigo dela.
    existe=$(gh api "repos/$GITHUB_REPOSITORY/git/matching-refs/tags/$alvo" \
      -q "any(.[]; .ref == \"refs/tags/$alvo\")")
    [[ $existe == false ]] ||
      erro "A tag $alvo já existe. Se essa versão já saiu, suba a do Cargo.toml e a do CHANGELOG.md. Se a tag foi criada à mão, apague-a em https://github.com/$GITHUB_REPOSITORY/tags e rode de novo."
    echo "Versão $alvo: ainda não saiu."
    ;;
  ci)
    fim=$((SECONDS + espera))
    while :; do
      # O mais novo dos ci-ok do commit. Enquanto os outros jobs rodam, ele ainda não existe. Uma
      # falha passageira da consulta não derruba a release: conta como "sem resposta".
      estado=$(gh api "repos/$GITHUB_REPOSITORY/commits/$alvo/check-runs?check_name=ci-ok" \
        -q '[.check_runs[] | select(.app.slug == "github-actions")] | sort_by(.id) | last
            | if . == null then "sem ci-ok" else .conclusion // .status end') || estado="sem resposta"
      case $estado in
        success)
          echo "Commit $alvo: o ci-ok passou."
          exit 0
          ;;
        "sem ci-ok" | "sem resposta" | queued | in_progress | waiting | pending | requested) ;;
        *)
          erro "O ci-ok do commit $alvo não passou ($estado). Rode a CI de novo nesse commit e depois repita a release."
          ;;
      esac
      ((SECONDS < fim)) || erro "O ci-ok do commit $alvo não terminou em $((espera / 60)) min ($estado)."
      echo "Esperando o ci-ok ($estado)..."
      sleep "$intervalo"
    done
    ;;
  *) erro "Parte desconhecida: $parte" ;;
esac
