# Novidades da versão: tela de atualização e changelog depois de atualizar

Status: ready-for-human
Depende de: nada (usa o atualizador que já existe em `desktop/src/update.rs`)

## Objetivo

- Ao abrir, quando há versão nova, o app mostra uma janela própria antes da tela principal:
  "Atualizando para a versão X", a lista curta do que mudou e o andamento.
- Na primeira abertura depois de atualizar, um modal "Novidades da versão X" mostra a mesma lista,
  com um link para o changelog completo na página da release.
- A lista é curta: até 5 itens de uma linha, na língua de quem usa, sem detalhe técnico.

## De onde vem a lista (decisão)

Um `CHANGELOG.md` na raiz, escrito à mão, uma seção por versão:

```markdown
## 0.1.6

- O microfone abre sem chiado ao desmutar ou apertar o Push-to-Talk.

## 0.1.5

- O microfone e o fone salvos funcionam de cara ao entrar na voz.
- Aviso "Seu áudio não sai" quando os outros não te ouvem.
- Log em `%APPDATA%\Call\log.txt` para mandar quando algo der errado.
```

- **Quem escreve:** cada PR que muda algo visível acrescenta a sua linha na seção da versão que
  ele sobe (no fluxo de hoje, cada PR já sobe a versão). Entra na revisão do PR, como o resto.
- **Release (`release.yml`):** extrai a seção da versão da tag e a põe no `notes` do
  `latest.json` (o atualizador já lê esse campo, que chega como `Update::body`) e no texto da
  release, acima das notas automáticas do GitHub (`--generate-notes`, com os PRs e o link
  "Full Changelog"). Sem seção para a versão, o job falha: release sem novidades não sai.
- **Modal depois de atualizar:** o app embute o `CHANGELOG.md` no build (`include_str!`) e mostra a
  seção da própria versão. Não precisa de rede, e o texto é exatamente o da release.
- **Link "Changelog completo":** `https://github.com/ncfcj/call/releases/tag/v<versão>`.

Por que não outras fontes:
- **Mensagem da tag:** some da revisão do PR e é fácil esquecer na hora da tag.
- **Notas automáticas do GitHub:** são títulos de PR, técnicos e em inglês no cabeçalho.
- **Arquivo por versão:** é mais um arquivo por PR, sem ganho sobre uma seção.

## Escopo inicial

- `CHANGELOG.md` com as seções 0.1.5 e 0.1.6, e a regra no fluxo e no `README.md`.
- `release.yml`: o `notes` no `latest.json` e o texto da release a partir da seção.
- **Tela de atualização na abertura:** substitui o "instala sozinho, calado" de hoje, que só
  mostrava a faixa no topo.
  - Mostra a versão, a lista e "Baixando e instalando...". O instalador fecha e reabre o app, como
    hoje.
  - Se falhar: o erro, "Tentar de novo" e "Continuar sem atualizar".
- **Faixa no topo:** continua igual para a versão nova achada com o app aberto (a cada 6 h ou
  durante uma chamada), com um "Ver novidades" que abre a lista.
- **Modal de novidades:** aparece uma vez por versão. A última versão vista fica em
  `%APPDATA%\Call\config.txt` (`settings.rs`). Fecha com "Ok" ou Esc. Também abre pela aba
  "Sobre" das Configurações.

## Fora do escopo

Changelog em mais de uma língua (fica com `.scratch/selecao-de-idioma/`), histórico de todas as
versões dentro do app, escolher não atualizar para sempre.

## Pontos de atenção

- **Primeira instalação:** quem nunca viu versão nenhuma não deve receber o modal; só quem veio
  de uma versão anterior. Na primeira abertura, gravar a versão atual sem mostrar nada.
- **Abrir o link no navegador:** o app ainda não abre links. Resolver com o que o Windows já tem
  (`explorer <url>` ou `ShellExecuteW`), sem dependência nova se der.
- **Markdown:** a lista é só `- item`. O app mostra cada linha como texto, sem renderizar
  Markdown (crases viram texto puro).

## Issues

1. `01-changelog-na-release.md`: `CHANGELOG.md` e o `release.yml` usando a seção.
2. `02-tela-de-atualizacao.md`: a janela de atualização na abertura (depende da 01).
3. `03-modal-de-novidades.md`: o modal depois de atualizar e na aba Sobre (depende da 01).
