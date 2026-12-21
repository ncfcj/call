# Compila o call-server e o client. O último estágio é a imagem do Render (ver render.yaml); o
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
# Os estágios server e web compilam ao mesmo tempo: o registry fica com um de cada vez (sem o
# locked, os dois descompactam o mesmo crate e um falha com "File exists"), e cada um tem o seu target.
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,target=/src/target,id=call-target-server \
    --mount=type=secret,id=nexus_ssh,required=false \
    . /toolchain && . /nexus-git && cargo build --locked --release -p call-server && cp target/release/call-server /call-server

FROM scratch AS binario
COPY --from=server /call-server /

FROM base AS web
# A soma SHA-256 garante que o executável baixado é o esperado.
ADD --checksum=sha256:26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f \
    https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz /trunk.tar.gz
RUN tar -xzf /trunk.tar.gz -C /usr/local/bin
# CALL_API_URL vazia: o client usa a origem da própria página.
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,target=/src/target,id=call-target-web \
    --mount=type=secret,id=nexus_ssh,required=false \
    . /toolchain && . /nexus-git && rustup target add wasm32-unknown-unknown \
    && cd web && CALL_API_URL= trunk build --release --locked --dist /web \
    && find /web -type f -exec gzip -9 --keep {} +

FROM debian:bookworm-slim
# Certificados para o envio ao Sentry por HTTPS.
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=server /call-server /usr/local/bin/
COPY --from=web /web /web
ENV WEB_DIR=/web BIND_ADDR=0.0.0.0:10000 LOG_FORMAT=json
EXPOSE 10000
USER nobody
CMD ["call-server"]
