# CHANGELOG.md e a release usando a seção da versão

Status: resolved

## O que fazer

- `CHANGELOG.md` na raiz com as seções `## 0.1.6` e `## 0.1.5` (ver a spec), até 5 itens curtos
  cada.
- `release.yml`: extrair a seção da versão da tag (sem o `v`). Falhar se ela não existir. Pôr o
  texto no campo `notes` do `latest.json` e, no texto da release, acima das notas automáticas,
  com o link "Changelog completo".
- Regra do fluxo: cada PR que sobe a versão acrescenta a sua linha. Registrar no `README.md` e no
  `docs/agents/` onde o fluxo está.
- Um teste de unidade para a extração da seção. A função fica no `call-core` ou no `desktop`,
  porque o modal da 03 usa a mesma.

## Como conferir

Rodar o trecho do `release.yml` localmente com a tag `v0.1.6`: sai o `latest.json` com `notes`, e
a tag `v9.9.9` falha.

## Comments

- A extração ficou num script PowerShell (`scripts/notas-da-versao.ps1`), não em Rust: quem a usa
  agora é o `release.yml`, que roda em PowerShell. O modal da 03 precisa da mesma regra em Rust
  (a seção `## <versão>` até a próxima `## `) e leva o seu teste de unidade.
- Além da release, o job `lint` do CI roda o script com a versão do `Cargo.toml`: um PR que sobe a
  versão sem a linha no `CHANGELOG.md` falha antes do merge, não só na tag.
- O texto da release: a lista do `CHANGELOG.md` em cima e as notas automáticas do GitHub embaixo
  (`--notes-file` com `--generate-notes`). O link "Changelog completo" do app aponta para essa
  página, então ela não precisa de um link para si mesma.
- O `CHANGELOG.md` começa só com a 0.1.5. A linha da 0.1.6 entra com o PR #22, quando ele for
  atualizado com a `main`.
- Sem subir a versão: este PR não muda o app.
- Teste: `scripts\teste-notas-da-versao.ps1` (passa 7 de 7 aqui). O `release.yml` só roda de
  verdade na próxima tag.
- Comprovada na release da v0.1.6 (30/11): as novidades saíram no texto da release e no
  `notes` do `latest.json`, depois da correção do código de saída do script (#28).
