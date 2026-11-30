# Modal de novidades depois de atualizar

Status: ready-for-agent
Depende de: 01

## O que fazer

- **Quando aparece:** na primeira abertura de uma versão nova, um modal "Novidades da versão X"
  com a seção do `CHANGELOG.md` embutido (`include_str!`) e o link "Changelog completo"
  (`https://github.com/ncfcj/call/releases/tag/vX`), que abre no navegador.
- **Última versão vista:** fica em `config.txt` (`settings.rs`). Na primeira instalação, grava a
  versão sem mostrar o modal.
- **Fechar:** com "Ok" ou Esc. A aba "Sobre" das Configurações ganha "Novidades desta versão",
  que abre o mesmo modal.

## Como conferir

Script em `scripts/` que troca a versão vista no `config.txt` para uma anterior, abre o app e
confere o modal, o link e que ele não volta na abertura seguinte.
