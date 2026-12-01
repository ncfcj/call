# Modal de novidades depois de atualizar

Status: resolved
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

## Comments

- A versão vista fica em `seen=` no `config.txt` (`settings.rs`). O `save_settings` do chat
  grava as outras escolhas sem apagar esse campo.
- Quando aparece (`update::news_at_open`): só quando a versão vista é outra. Sem `seen` (a 0.1.6 e
  as anteriores não gravavam), aparece só se havia sessão salva no cofre, porque quem já usava o
  Call veio de uma atualização. Instalação nova não vê o modal. Também não aparece se a seção da
  versão estiver vazia.
- As novidades vêm do `CHANGELOG.md` embutido (`include_str!`, `update::current_notes`). Um teste
  falha se faltar a seção da versão do `Cargo.toml`.
- O modal é o mesmo do "Ver novidades" da faixa (`Notes::Update` ou `Notes::Current`, em
  `main.rs`). Fecha com "Ok", Esc ou um clique fora, e tem "Changelog completo", que abre a
  página da release pelo `explorer`, sem dependência nova.
- A aba Sobre ganhou "Novidades desta versão".
- v0.1.7. Teste: `scripts	este-desktop-novidades.ps1`.
- A pedido: o modal não aparece na tela de conexão nem no login. Ele espera o app principal
  (`news_pending`, ligado no `start_chat`) e abre por cima dele. O iced 0.14 não desfoca o que
  está por trás de um elemento: o "leve blur" é um véu preto de 35% e uma sombra difusa no
  cartão, com o app visível atrás.
- **Testado e aprovado pelo usuário** (30/11), com o modal por cima do app principal.
