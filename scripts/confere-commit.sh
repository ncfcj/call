#!/bin/bash
# Confere se um commit pode virar release: está na main e o check ci-ok dele passou.
# O release.yml chama as duas partes em separado: "main" antes de compilar e "ci" antes de
# publicar. A CI da main ainda pode estar rodando quando a tag chega, e a compilação aproveita a
# espera. Precisa do gh, com GH_TOKEN e GITHUB_REPOSITORY no ambiente.
#
#   scripts/confere-commit.sh main <sha>
#   scripts/confere-commit.sh ci <sha>
set -euo pipefail

parte=${1:?use: confere-commit.sh main|ci <sha>}
sha=${2:?use: confere-commit.sh main|ci <sha>}
# Quanto esperar pela CI, em segundos, e o intervalo entre as consultas.
espera=${CALL_ESPERA_CI:-1800}
intervalo=${CALL_INTERVALO_CI:-20}

erro() {
  echo "::error::$1"
  exit 1
}

case $parte in
  main)
    # "behind" ou "identical": o commit já está na main.
    relacao=$(gh api "repos/$GITHUB_REPOSITORY/compare/main...$sha" -q .status)
    [[ $relacao == behind || $relacao == identical ]] ||
      erro "O commit $sha não está na main ($relacao). A tag precisa apontar para um commit da main."
    echo "Commit $sha: está na main."
    ;;
  ci)
    fim=$((SECONDS + espera))
    while :; do
      # O mais novo dos ci-ok do commit. Enquanto os outros jobs rodam, ele ainda não existe. Uma
      # falha passageira da consulta não derruba a release: conta como "sem resposta".
      estado=$(gh api "repos/$GITHUB_REPOSITORY/commits/$sha/check-runs?check_name=ci-ok" \
        -q '[.check_runs[] | select(.app.slug == "github-actions")] | sort_by(.id) | last
            | if . == null then "sem ci-ok" else .conclusion // .status end') || estado="sem resposta"
      case $estado in
        success)
          echo "Commit $sha: o ci-ok passou."
          exit 0
          ;;
        "sem ci-ok" | "sem resposta" | queued | in_progress | waiting | pending | requested) ;;
        *)
          erro "O ci-ok do commit $sha não passou ($estado). Rode a CI de novo nesse commit e depois repita a release."
          ;;
      esac
      ((SECONDS < fim)) || erro "O ci-ok do commit $sha não terminou em $((espera / 60)) min ($estado)."
      echo "Esperando o ci-ok ($estado)..."
      sleep "$intervalo"
    done
    ;;
  *) erro "Parte desconhecida: $parte" ;;
esac
