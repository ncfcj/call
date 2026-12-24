# Packages e o registro de contêineres (ghcr)

O GitHub Packages guarda pacotes npm, Maven, Gradle, NuGet, RubyGems e **imagens de contêiner** em
`ghcr.io`. Não há registro de crates do Rust: para crate privado, use dependência por Git, com `rev`.

## Permissão é do pacote

No ghcr, o pacote é do **dono** (pessoa ou organização) e tem acesso e visibilidade próprios. Ligar o pacote
a um repositório faz ele herdar as permissões de lá.

- Pacote novo nasce **privado**, mesmo em repositório público.
- A ligação é feita com uma etiqueta no Dockerfile:

```dockerfile
LABEL org.opencontainers.image.source=https://github.com/DONO/REPO
```

- Workflow de **outro** repositório só acessa com autorização na página do pacote, em "Manage Actions
  access". É a causa comum do `denied` com `packages: write` declarado.
- Baixar imagem pública do ghcr não pede login. Nos outros registros do Packages pede, até para pacote público.

[oficial: [Package permissions](https://docs.github.com/en/packages/learn-github-packages/about-permissions-for-github-packages), [Connecting a repository](https://docs.github.com/en/packages/learn-github-packages/connecting-a-repository-to-a-package)]

## Quem entra com o quê

| De onde | Credencial |
|---|---|
| Workflow, pacote do próprio repositório | `GITHUB_TOKEN` com `packages: write` |
| Servidor que só baixa | Token **clássico** com só `read:packages` |
| Computador que publica | Clássico com `write:packages` |

O registro ainda **não aceita fine-grained**. [oficial: [Container registry](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry)]
O token clássico de leitura enxerga **todos** os pacotes da conta: dê validade e guarde só no servidor. O
`docker login` o grava em `~/.docker/config.json`, em texto simples se não houver cofre configurado.

```bash
printf '%s' "$TOKEN" | docker login ghcr.io -u USUARIO --password-stdin
```

## Etiqueta anda, digest não

| Referência | Muda? | Use para |
|---|---|---|
| `app:latest`, `app:main` | A cada publicação | Testar |
| `app:sha-abc1234` | Só se alguém publicar por cima | Deploy ligado a um commit |
| `app:1.4.2` | Idem | Versão para outras pessoas |
| `app@sha256:...` | **Nunca** | Produção, e imagem base em que você confia |

Um deploy que guarda a etiqueta do commit sabe dizer o que está no ar e voltar. Um deploy de `latest` não
sabe nenhuma das duas coisas. O tag de versão curta (`1.4`) serve a quem quer receber correções sozinho.

## Limites e custo

- Cada camada até 10 GB; envio com prazo de 10 minutos.
- **O ghcr está gratuito**, em espaço e tráfego. O GitHub promete avisar um mês antes de cobrar.
- Os outros registros são grátis para pacote público. Em privado, a cota é dividida com os artefatos do
  Actions: 500 MB de espaço e 1 GB de tráfego por mês no Free.

[oficial: [Packages billing](https://docs.github.com/en/billing/concepts/product-billing/github-packages)]

## Limpeza

- Imagem com várias arquiteturas são **vários** manifestos. Apagar "os sem etiqueta" pode apagar as partes
  de uma imagem com etiqueta. Teste a limpeza com simulação antes.
- Nunca apague a imagem que está em produção, nem a anterior.
- Versão pública com mais de 5.000 downloads só sai com o suporte. Dá para restaurar em até 30 dias.
  [oficial: [Deleting packages](https://docs.github.com/api/article/body?pathname=%2Fen%2Fpackages%2Flearn-github-packages%2Fdeleting-and-restoring-a-package)]

## Release, pacote ou artefato

| Quero guardar | Lugar |
|---|---|
| Instalador para as pessoas baixarem | Release |
| Imagem de servidor | ghcr |
| Exe de teste de um PR, relatório de cobertura | Artefato do Actions, com prazo curto |
| Dependências compiladas entre execuções | Cache do Actions |
