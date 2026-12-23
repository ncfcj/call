# Os testes do Call e do Nexus

Retrato de 23/12/2026. Confira no repositório antes de se apoiar num detalhe. A referência oficial dos portões é o `docs/qualidade.md`.

## Onde fica cada teste

| Mexi em... | Teste em... | Com o quê |
|---|---|---|
| Regra pura do client (`crates/core`) | `mod tests` do arquivo | `#[test]` |
| Contrato (`crates/proto`) | `mod tests` do **próprio `proto`** | Ida e volta do JSON |
| Rota, permissão, banco (`server/`) | `server/tests/<assunto>.rs` | `#[sqlx::test(migrations = "../migrations")]` e os ajudantes de `common` |
| Chamadas REST e WebSocket (`crates/api-client`) | `crates/api-client/tests/` | Servidor de mentira em `127.0.0.1:0` |
| Miolo do Android (`crates/mobile`) | `src/state_tests.rs` para a regra, `tests/` para a conexão e o app inteiro | Servidor de mentira que obedece ao teste, ou o `call-server` de verdade |
| Telas do Android | `android/app/src/test/` | Robolectric, Compose e o `FakeApp` |
| App desktop (`desktop/`) | `mod tests` para a decisão, `scripts/teste-desktop-*.ps1` para o que se vê e se ouve | `#[test]` e roteiro à mão |
| Conexão do Nexus (`nexus-transporte`) | `tests/contrato.rs`, **obrigatório** | `RedeSimulada` com semente |
| Servidor do Nexus (`nexus-sfu`) | `tests/sala.rs`, `tests/atraso.rs` | Cliente e servidor reais, rede ruim de mentira |
| Vídeo (`nexus-video`) | `tests/openh264.rs`, `tests/automatico.rs` | Quadro sintético: codifica, decodifica e compara |
| Script de servidor (`deploy/`, `scripts/*.sh`) | `scripts/teste-*.sh` | Cópia de teste, com dublê do GitHub |

## O que barra um PR

- **Call:** o check `ci-ok`, que exige `lint`, `test`, `supply-chain` e `mutation`. O CodeQL, o APK, o executável de teste e os testes só de Windows informam e não barram.
- **Nexus:** `linux` (formato, clippy, testes), `windows` e `docker` (a imagem sobe e responde no `/saude`). O deploy só aceita commit com os três verdes. Não há mutação nem `cargo deny` lá.

## Rodar

```text
docker compose up -d                      # o Postgres dos testes do servidor
cargo test --workspace
cargo test -p call-server --test timeout  # um arquivo
cargo test -p call-core voice_controls    # um nome
cargo clippy --workspace --all-targets -- -D warnings
git diff origin/main... > /tmp/pr.diff && cargo mutants --workspace --in-diff /tmp/pr.diff
```

Os testes do servidor precisam de `DATABASE_URL`. Sem Docker, um Postgres local serve, com um superusuário.

## O que o CI não vê

Saiba disto ao revisar, porque o verde não cobre:

1. **O `desktop/` está fora da mutação** (`.cargo/mutants.toml`). É o client principal. Por isso, **tire a decisão da tela** e ponha em `crates/core`, onde a mutação alcança.
2. **O CI obrigatório roda no Linux.** O que é `#[cfg(windows)]` no desktop só é compilado pelo "Exe de teste", que não barra. Olhe esse check antes do merge.
3. **A mutação roda só os testes do pacote mudado.** Regra nova no `proto` testada só pelo `server` aparece como sobrevivente.
4. **Som, câmera, placa de vídeo, dois PCs e rede de casa** só se provam à mão. Diga no PR o que ficou por conferir e com qual roteiro.
5. **Desempenho da tela** tem folga no teste. Mudou o caminho do vídeo, rode a tabela do `atraso.rs` à mão e ponha antes e depois no PR.

## Armadilhas daqui

- **Dois relógios.** O teste controla o relógio que passa por parâmetro. O `now()` do Postgres, não: para vencer um prazo do banco, mude a linha no banco.
- **`desktop/` compilando não é tela funcionando.** Diga o que foi visto e em qual sistema.
- **Eventos em ordem:** ao testar aviso, estado e disco juntos, descubra o **último** efeito e espere por ele. Veja o caso em [instaveis.md](instaveis.md).
- **Segredo de teste** é texto inventado e óbvio (`segredo-de-teste-...`). O Call é público.
