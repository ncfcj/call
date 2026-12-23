# Releases, tags e versões

Tag é do Git: um nome para um commit. **Release** é do GitHub: uma página presa a uma tag, com notas e
arquivos. Apagar a release não apaga a tag.

## Regras que não envelhecem

1. **Versão publicada não muda.** Errou? Lance outra. [norma: [SemVer 2.0.0, regra 3](https://semver.org/)]
2. **Construa a partir da tag**, no CI, nunca do computador de alguém.
3. **A versão tem uma fonte só** no código, e o CI confere que a tag bate com ela.
4. **Publique com tudo dentro.** Rascunho, arquivos, conferência e só então publicar.
5. **Quem baixa consegue conferir**: assinatura, digest ou atestado.

## Numeração

SemVer: `MAIOR.MENOR.CORREÇÃO`. Sobe o maior quando quebra compatibilidade, o menor quando acrescenta e a
correção quando conserta. Em `0.y.z` tudo pode mudar. `1.0.0-rc.1` vem **antes** de `1.0.0`. O `v` faz
parte do nome da tag, não da versão.

SemVer foi feito para **bibliotecas**. Num aplicativo, "compatibilidade" é outra coisa: formato dos dados
salvos, protocolo com o servidor e atualização a partir da versão antiga.

**Vários produtos no mesmo repositório** pedem um prefixo por produto (`v1.2.3`, `android-v0.3.0`). Cada
gatilho e cada regra usa o seu padrão. Atenção: `v*` não casa com `android-v...`, mas `*` casa com tudo.

## A release "latest" é uma só por repositório

`/releases/latest` e `/releases/latest/download/ARQUIVO` apontam para ela. Muitos atualizadores leem esse
endereço, e aqui mora o pior acidente: a release de **outro produto** vira a "latest" e o atualizador para
de achar o arquivo.

- Rascunho e pré-release nunca são "latest".
- Na API, `make_latest` tem `true` como **padrão** em toda release publicada. Com o `gh`, o padrão é
  automático, por data e versão. **Não confie no padrão**: diga `--latest` ou `--latest=false`.
- A data que conta é a do **commit**, não a da publicação. A v0.28.0 do Call tem `created_at` igual ao
  horário do commit, 38 minutos antes de ser publicada. [medido em 23/12/2026]
- Depois de publicar, confira: `gh api repos/DONO/REPO/releases/latest --jq .tag_name`.

[oficial: [Releases API](https://docs.github.com/en/rest/releases/releases), [Linking to releases](https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases), [gh release create](https://cli.github.com/manual/gh_release_create)]

## Releases imutáveis

Em Settings > General > Releases > **Enable release immutability**. Vale para as **futuras**. Depois de
publicada:

| Trava | Continua livre |
|---|---|
| Os arquivos: nem trocar, nem apagar, nem acrescentar | Título e notas |
| A tag: não move e não some enquanto a release existir | Marcar como pré-release ou latest |
| O **nome da tag não pode ser reutilizado**, nem apagando a release, nem recriando o repositório | |

O GitHub gera um atestado com a tag, o commit e os arquivos. Quem baixa confere:

```bash
gh release verify v1.2.3
gh release verify-asset v1.2.3 ./instalador.exe
```

[oficial: [Immutable releases](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases), [Verifying](https://docs.github.com/en/code-security/how-tos/secure-your-supply-chain/secure-your-dependencies/verifying-the-integrity-of-a-release)]

**Vale a pena.** Em março de 2026, um invasor moveu 76 das 77 tags do `trivy-action` para código que roubava
segredos. A 0.35.0, publicada com a imutabilidade ligada, não foi afetada.
[incidente: [GHSA-69fq-xp46-6x23](https://github.com/aquasecurity/trivy/security/advisories/GHSA-69fq-xp46-6x23)]

**Antes de ligar**, veja o que quebra:

- A opção vale para o **repositório inteiro**. Uma release "sempre a mais nova", cujos arquivos são
  trocados com `gh release upload --clobber`, **deixa de funcionar**. Troque por um arquivo no Pages, pelo
  seu servidor, por um repositório só para ela, ou pela busca da release mais nova com o prefixo do produto.
- Um passo que acrescenta arquivos depois de publicar passa a falhar. Junte tudo antes.
- Release defeituosa queima o número: a correção é a versão seguinte.

O `gh release create TAG arquivos...` já cria o rascunho, envia os arquivos e publica no fim.

## Notas da release

`--generate-notes` lista os PRs desde a versão anterior. O `.github/release.yml` organiza por etiqueta:

```yaml
changelog:
  exclude:
    labels: [fora-das-notas]
  categories:
    - title: Novidades
      labels: [novidade]
    - title: Correções
      labels: [correcao]
    - title: Outras mudanças
      labels: ["*"]
```

A ordem importa: o PR entra na primeira categoria que casa, e `"*"` pega o resto.
[oficial: [Generated notes](https://docs.github.com/en/repositories/releasing-projects-on-github/automatically-generated-release-notes)]

Lista de PRs serve a quem programa. Para quem **usa**, mantenha um `CHANGELOG.md` escrito à mão, com
novidade e não commit, e ponha-o acima da lista automática (`--notes-file` junto com `--generate-notes`).

Com dois produtos, a "versão anterior" escolhida sozinha pode ser a do outro. Diga qual é com
`--notes-start-tag`.

## Quem inicia a release

| Gatilho | Bom para | Cuidado |
|---|---|---|
| Push de tag `v*` | Projeto em que alguém dá a tag no terminal | A tag nasce antes da prova: se o build falha, ficou uma tag sem release |
| **`workflow_dispatch`** na `main` | Publicar pelo navegador ou celular | O próprio workflow cria a tag **no fim**, com `--target "$GITHUB_SHA"` |
| `release: published` | Reagir a uma release, como avisar ou enviar a outra loja | Não dispara se a release foi feita com o `GITHUB_TOKEN` |

- Enviar **mais de três tags de uma vez não gera evento nenhum**. Envie uma por vez.
- `prereleased` não dispara para pré-release que saiu de rascunho. Use `published`.
- `workflow_dispatch` só aparece se o arquivo já está na branch padrão.

[oficial: [Events](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows)]

O modelo recomendado para projeto novo, sem tag órfã:

```yaml
name: Release
on:
  workflow_dispatch:
concurrency:
  group: release
  cancel-in-progress: false
permissions:
  contents: read
jobs:
  build:
    if: github.ref == 'refs/heads/main'
    runs-on: ubuntu-latest
    outputs:
      versao: ${{ steps.versao.outputs.versao }}
    steps:
      - uses: actions/checkout@v7
      - id: versao
        env:
          GH_TOKEN: ${{ github.token }}
        run: |
          versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
          [[ -n $versao ]] || { echo "::error::Não achei a versão."; exit 1; }
          if gh release view "v$versao" >/dev/null 2>&1; then
            echo "::error::A v$versao já saiu. Suba a versão."; exit 1
          fi
          echo "versao=$versao" >> "$GITHUB_OUTPUT"
      - run: ./scripts/montar.sh dist/
      - uses: actions/upload-artifact@v7
        with:
          name: dist
          path: dist/
          if-no-files-found: error
  publicar:
    needs: build
    runs-on: ubuntu-latest
    environment: release
    permissions:
      contents: write
      id-token: write
      attestations: write
    steps:
      - uses: actions/checkout@v7
      - uses: actions/download-artifact@v8
        with:
          name: dist
          path: dist/
      - uses: actions/attest@v4
        with:
          subject-path: dist/*
      - env:
          GH_TOKEN: ${{ github.token }}
          VERSAO: ${{ needs.build.outputs.versao }}
        run: |
          gh release create "v$VERSAO" dist/* --target "$GITHUB_SHA" \
            --title "v$VERSAO" --generate-notes --latest
```

O job que constrói roda código de terceiros e só lê. O que publica tem escrita e não compila nada. As
versões das actions mudam: confira a atual e trave-as ([08](08-seguranca.md)).

## Assinatura do atualizador

HTTPS prova que o arquivo veio do GitHub. **Não prova que foi você quem o fez.** Um app que se atualiza
sozinho precisa conferir uma assinatura com chave pública **embutida no app**, para que nem uma conta do
GitHub invadida consiga distribuir código. O arquivo de versão deve subir **depois** do instalador.

## Limites

Até 1.000 arquivos por release, cada um com menos de 2 GiB, sem limite declarado de tráfego. Cada arquivo
traz o digest SHA-256 na API. Os zips do código são gerados na hora e **não** passam no `verify-asset`.
[oficial: [About releases](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases)]

## Antes de publicar

- [ ] O check resumo está verde no commit exato da release.
- [ ] A versão do código é a da tag e nunca saiu antes.
- [ ] As novidades estão escritas para quem usa.
- [ ] Todos os arquivos estão no rascunho, assinados.
- [ ] A opção "latest" está dita, não suposta.
- [ ] A versão anterior foi atualizada para esta, num computador de verdade.
- [ ] Servidor e app antigos continuam se entendendo durante a transição.
