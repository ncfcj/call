#!/usr/bin/env bash
# Monta o APK do protótipo. Precisa de ANDROID_HOME, ANDROID_NDK_HOME, cargo-ndk, gradle 8.14 e
# acesso ao repositório do Nexus. ABIS="arm64-v8a x86_64" para rodar também no emulador.
set -euo pipefail
cd "$(dirname "$0")"
alvos=()
for abi in ${ABIS:-arm64-v8a}; do alvos+=(-t "$abi"); done
rm -rf app/src/main/jniLibs
(cd nativo && cargo ndk "${alvos[@]}" -P 29 -o ../app/src/main/jniLibs build --release)
gradle --no-daemon --quiet :app:lintRelease :app:assembleRelease
ls -l app/build/outputs/apk/release/app-release.apk
