#!/usr/bin/env bash
# Compila o miolo em Rust (crates/mobile) e gera o Kotlin que o chama. Rode antes do Gradle, e de
# novo quando o miolo mudar. Precisa de ANDROID_NDK_HOME, cargo-ndk e acesso ao repositório do
# Nexus. ABIS="arm64-v8a x86_64" para rodar também no emulador; ABIS="" só para os testes no PC.
set -euo pipefail
cd "$(dirname "$0")"
app="$PWD/app"
cd ..

# A biblioteca do PC serve para gerar o Kotlin e para os testes, que rodam sem celular.
cargo build -p call-mobile --lib
cargo build -p call-mobile --features bindgen --bin uniffi-bindgen
alvo="${CARGO_TARGET_DIR:-target}/debug"
rm -rf "$app/src/main/miolo" "$app/miolo-pc"
"$alvo/uniffi-bindgen" generate --no-format --language kotlin \
    --out-dir "$app/src/main/miolo" "$alvo/libcall_mobile.so"
mkdir -p "$app/miolo-pc"
cp "$alvo/libcall_mobile.so" "$app/miolo-pc/"

rm -rf "$app/src/main/jniLibs"
alvos=()
for abi in ${ABIS-arm64-v8a}; do alvos+=(-t "$abi"); done
if ((${#alvos[@]})); then
    # O release do workspace não corta os símbolos; no celular eles só ocupariam espaço.
    CARGO_PROFILE_RELEASE_STRIP=symbols cargo ndk "${alvos[@]}" -P 29 \
        -o "$app/src/main/jniLibs" build --release -p call-mobile --lib
    # O Opus e a transformada dele já vão dentro do miolo; soltas, só ocupariam espaço.
    rm -f "$app"/src/main/jniLibs/*/{libruopus,libspectrograms}.so
fi
