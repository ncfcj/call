#!/usr/bin/env bash
# Publica o dist/call-android.apk: a release da versão e, depois, a `android`, que aponta sempre
# para a mais nova. Usado pelo release-android.yml, que põe VERSAO, GITHUB_SHA e GH_REPO no
# ambiente, e as novidades no notas.md.
set -euo pipefail
cd "$(dirname "$0")/.."

tag="android-v$VERSAO"
apk="dist/call-android-$VERSAO.apk"
cp dist/call-android.apk "$apk"
IFS=. read -r maior menor correcao <<< "$VERSAO"
# O mesmo cálculo do versionCode em android/app/build.gradle.kts.
codigo=$((maior * 1000000 + menor * 1000 + correcao))

jq -n --argjson code "$codigo" --arg name "$VERSAO" --rawfile notes notas.md \
    --arg url "https://github.com/$GH_REPO/releases/download/$tag/$(basename "$apk")" \
    --arg sha256 "$(sha256sum "$apk" | cut -d' ' -f1)" \
    '{code: $code, name: $name, url: $url, sha256: $sha256, notes: ($notes | rtrimstr("\n"))}' \
    > dist/android.json

gh release create "$tag" "$apk" --target "$GITHUB_SHA" --latest=false \
    --title "Call para Android $VERSAO" --notes-file notas.md

# O android.json por último: só anuncia a versão com o APK dela já no ar.
{
    echo "O app do Call para Android, sempre na versão mais nova. Agora: $VERSAO."
    echo
    echo "Para instalar, abra o \`call-android.apk\` no celular. Depois disso, o app se atualiza."
    echo
    cat notas.md
} > dist/android.md
if gh release view android > /dev/null 2>&1; then
    gh release edit android --latest=false --notes-file dist/android.md
else
    gh release create android --target "$GITHUB_SHA" --latest=false \
        --title "Call para Android" --notes-file dist/android.md
fi
gh release upload android dist/call-android.apk --clobber
gh release upload android dist/android.json --clobber

# O app do Windows só acha as atualizações pela "latest". O --latest=false não basta: em 31/12/2026
# a android-v0.4.1 virou a "latest" mesmo com ele. Por isso a do Windows é marcada de novo aqui.
windows=$(gh release list --exclude-drafts --exclude-pre-releases --limit 100 --json tagName \
    --jq '[.[].tagName | select(startswith("v"))][0]')
gh release edit "$windows" --latest
ultima=$(gh api "repos/$GH_REPO/releases/latest" --jq .tag_name)
if [[ $ultima != "$windows" ]]; then
    echo "::error::A release latest é $ultima, e não a $windows: o app do Windows não se atualiza por ela."
    exit 1
fi
