# Compila o call-server. O último estágio é a imagem do Render (ver render.yaml); o
# estágio "binario" é só o executável, para a VM (ver scripts/deploy.ps1).
# bookworm tem uma glibc mais velha que a do Ubuntu 24.04 da VM, então o binário roda lá.
# O nome fixo do toolchain ignora o rust-toolchain.toml, que baixaria os extras de desenvolvimento.
FROM rust:1-bookworm AS base
WORKDIR /src
RUN echo "export RUSTUP_TOOLCHAIN=$(rustup toolchain list | head -n1 | cut -d' ' -f1)" >/toolchain
# O Cargo resolve o workspace inteiro, e o app desktop depende do Nexus (repositório privado): a
# deploy key só de leitura entra como segredo do build (nexus_ssh no compose), sem ficar na imagem,
# e o Cargo baixa pelo git do sistema (o .cargo/config.toml não entra no contexto).
RUN printf '%s\n' \
    'if [ -f /run/secrets/nexus_ssh ]; then' \
    '  mkdir -p ~/.ssh' \
    '  echo "github.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl" >>~/.ssh/known_hosts' \
    '  git config --global core.sshCommand "ssh -i /run/secrets/nexus_ssh -o IdentitiesOnly=yes"' \
    '  git config --global url."ssh://git@github.com/ncfcj/nexus".insteadOf https://github.com/ncfcj/nexus' \
    'fi' >/nexus-git
ENV CARGO_NET_GIT_FETCH_WITH_CLI=true
COPY . .

FROM base AS server
# O registry fica com um build de cada vez: dois ao mesmo tempo descompactam o mesmo crate, e um falha
# com "File exists".
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,target=/src/target,id=call-target-server \
    --mount=type=secret,id=nexus_ssh,required=false \
    . /toolchain && . /nexus-git && cargo build --locked --release -p call-server && cp target/release/call-server /call-server

FROM scratch AS binario
COPY --from=server /call-server /

FROM debian:bookworm-slim
# Certificados para o envio ao Sentry por HTTPS.
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=server /call-server /usr/local/bin/
ENV BIND_ADDR=0.0.0.0:10000 LOG_FORMAT=json
# Todo bloco de memória de 1 MB ou mais volta ao sistema assim que é solto. Sem isto, a glibc guarda os
# das imagens das mensagens: 12 envios de 9 MP deixaram o servidor em 245 MB, e o contêiner tem 256.
# Com isto (e 4 envios por vez), o pico foi de 147 MB, e depois ele voltou a 58.
ENV MALLOC_MMAP_THRESHOLD_=1048576
EXPOSE 10000
USER nobody
CMD ["call-server"]
