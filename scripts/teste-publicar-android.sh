#!/bin/bash
# Testa o fim do publicar-android.sh com um gh de mentira, em que a release do Android sempre toma
# o lugar de "latest": a do Windows precisa voltar. Roda em qualquer Linux com jq:
# bash scripts/teste-publicar-android.sh
set -uo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/bin" "$tmp/scripts" "$tmp/dist"
cp "$raiz/scripts/publicar-android.sh" "$tmp/scripts/"
echo apk >"$tmp/dist/call-android.apk"
echo "- Novidade" >"$tmp/notas.md"

cat >"$tmp/bin/gh" <<'SH'
#!/bin/bash
case "$1 $2" in
  "release create") echo "$3" >"$PASTA/latest" ;;
  "release edit") [[ " $* " == *" --latest "* && -z ${EMPERRADA:-} ]] && echo "$3" >"$PASTA/latest" ;;
  "release list")
    jq -r "${*: -1}" <<<'[{"tagName":"android-v9.9.9"},{"tagName":"v1.2.0"},{"tagName":"v1.1.0"}]' ;;
  "api "*) cat "$PASTA/latest" ;;
esac
exit 0
SH
chmod +x "$tmp/bin/gh"
export PATH="$tmp/bin:$PATH" PASTA=$tmp VERSAO=9.9.9 GITHUB_SHA=abc123 GH_REPO=dono/repo

falha() { echo "  FALHA $1"; exit 1; }
bash "$tmp/scripts/publicar-android.sh" >/dev/null || falha "a publicação deveria passar"
[[ $(<"$tmp/latest") == v1.2.0 ]] || falha "a latest ficou $(<"$tmp/latest")"
echo "  ok    a do Windows volta a ser a latest"
EMPERRADA=1 bash "$tmp/scripts/publicar-android.sh" >/dev/null && falha "a trava deveria barrar"
echo "  ok    a trava acusa se ela não voltar"
