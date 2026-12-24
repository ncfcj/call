# 11. iced (desktop)

O Call usa o iced **0.14**. Lido no código do `iced_core` 0.14.0 e do `iced_widget` 0.14.2, e testado onde está
dito, em 24/12/2026. Versão nova? Confira antes de repetir.

## O que o iced dá e o que falta

| Assunto | Situação no 0.14 |
|---|---|
| Tema | `Palette` de 6 cores; o resto é **gerado** em OKLCH (`palette::Extended`) |
| Temas prontos | 20 e poucos (Nord, Gruvbox, Catppuccin, Tokyo Night...). Ver [04](04-paletas.md) |
| Estados do botão | normal, mouse em cima, pressionado, desabilitado. **Não há foco** |
| Foco pelo Tab | só `text_input` e `text_editor` |
| Leitor de tela | não há árvore de acessibilidade |
| Animação | `iced::Animation`, novo no 0.14 |
| Claro ou escuro do sistema | `iced::system::theme()` e `iced::system::theme_changes()` |
| Preferência por menos movimento | o iced não informa. Ler do Windows é trabalho nosso; até lá, animação curta e pouca |
| Escala da interface | `.scale_factor(...)` na aplicação |
| Espaço entre letras, reticências | não existem. O Call corta nomes com o `ellipsize` do `chat.rs` |
| Dica | `tooltip(...).delay(...)`; o atraso padrão é **zero** |
| Teste sem janela | sim, novo no 0.14 (feature `tester`) |

## As armadilhas

**1. O texto que você pediu pode não ser o que sai.** Cada par gerado passa por `readable`, que exige 6:1
(`Color::is_readable_on`). Abaixo disso, o iced troca a cor do texto por outra, e nem sempre a troca é boa.
Medido com a paleta grafite e brasa:

| Par gerado pelo iced | Texto usado | Contraste |
|---|---|---|
| `primary.base`, com `#e8743b` | `#391707`, e não o texto da paleta | 5,38 |
| `primary.strong`, o mouse em cima | `#2f0e01` | **3,95**, reprova |
| `secondary.base`, o botão cinza | `#1c1a18` | **4,29**, reprova |

Por isso: **não use `button::primary`, `secondary`, `success` e `danger` como estão** em tela que importa.
Escreva o estilo com os tokens do app, e teste os pares.

**2. O padrão do iced já é parecido com o Discord.** `Palette::DARK` tem fundo `#2B2D31` e destaque `#5865F2`.
Tela que esquece o tema, ou widget sem estilo próprio, volta para lá. Uma cor inesperada na captura costuma
ser isso.

**3. `Theme` não guarda os seus papéis.** São só 6 cores. Os outros papéis ficam em tokens seus: constantes com
um tema só, ou uma estrutura escolhida em tempo de execução quando houver claro e escuro.

**4. Tamanho de texto padrão é 16.** Texto sem `.size(...)` sai maior que o resto.

## Tokens

```rust
/// Um lugar só para cor, espaço, raio e texto. Nenhum número solto nas telas.
pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const RADIUS_CONTROL: f32 = 8.0;
pub const TEXT_BODY: f32 = 14.0;
```

Com dois temas ou mais, prefira `struct Colors { fundo: Color, ... }` com um valor por tema e passe a
referência para as funções de tela. Um teste percorre **todos** os temas e mede os pares, como o
`text_passes_on_every_surface` do `theme.rs` já faz com o tema de hoje.

## Um botão com todos os estados

```rust
pub fn primary_button(_: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Active => ACCENT,
        button::Status::Hovered => ACCENT_HOVER,
        button::Status::Pressed => ACCENT_PRESSED,
        button::Status::Disabled => ACCENT.scale_alpha(0.4),
    };
    button::Style {
        background: Some(background.into()),
        text_color: ON_ACCENT,
        border: Border { radius: 8.0.into(), ..Border::default() },
        ..button::Style::default()
    }
}
```

Botão sem `on_press` fica desabilitado. Diga por quê, numa dica.

## Animação que para sozinha

```rust
// Estado: `drawer: Animation<bool>`, criado com
// Animation::new(false).quick().easing(Easing::EaseOut)   // 200 ms

fn subscription(app: &App) -> Subscription<Msg> {
    if app.drawer.is_animating(app.now) {
        window::frames().map(Msg::Frame) // só pede quadros enquanto anima
    } else {
        Subscription::none()
    }
}
```

No `update`: o clique chama `app.drawer.go_mut(aberta, Instant::now())`, e `Msg::Frame(now)` guarda `now`. Na
tela: `app.drawer.interpolate(24.0, 0.0, app.now)`. Deixar `window::frames()` sempre ligado redesenha sem parar,
contra a regra do app parado. Os dois trechos acima foram compilados com o iced 0.14.0, e o teste confirmou que a
animação termina.

## Fontes

- Carregue com `.font(include_bytes!(...))` na aplicação e defina `.default_font(Font::with_name("..."))`. O
  nome é o da **família dentro do arquivo**, não o do arquivo. Nome errado cai na fonte do sistema sem avisar.
- Peso: `Font { weight: font::Weight::Semibold, ..Font::with_name("...") }`.
- **Fonte variável:** no `cosmic-text` 0.15, que o iced usa, o eixo de peso funciona. Testado: a Atkinson
  Hyperlegible Next variável (um arquivo de 114 KB) saiu diferente em 400, 600 e 700, na largura e na tinta. Só
  o peso é controlado; largura e tamanho ótico ficam no padrão do arquivo. O teste foi no `cosmic-text`, sem a
  janela do iced: confirme na tela antes de adotar.
- Emoji e outros alfabetos caem na fonte do sistema. Teste uma mensagem com emoji.

## Desempenho do desenho

- O 0.14 redesenha quando algo pede. Relógio e medidor pedem: use a menor frequência que serve (1 s para o
  relógio).
- Sombra grande e transparência em camadas custam. Aqui o custo se soma ao do jogo.
- Lista longa: `lazy` ou desenhar só o que aparece.

## Bibliotecas em volta

| Biblioteca | O que traz | Decisão sugerida |
|---|---|---|
| [`iced_aw`](https://docs.rs/iced_aw) 0.14 (MIT) | abas, menu de contexto, seletor de cor e de data, selo | pegar **uma** peça por vez, quando ela poupar trabalho. O seletor de cor serve para a spec `aparencia` |
| [`iced-shadcn`](https://docs.rs/iced-shadcn) 0.5 (MIT) | peças no estilo shadcn/ui | não adotar: interface instável, pouca documentação, e a cara é a de todo mundo |
| [`libcosmic`](https://github.com/pop-os/libcosmic) | o kit do COSMIC, sobre uma variação do iced | estudar o sistema de tema. Não dá para usar junto com o iced comum |
| Lucide, Phosphor | ícones | copiar os SVGs usados ([06](06-layout-e-forma.md)) |

Sair do iced (Slint, egui, Tauri) por causa do visual não se justifica: o que falta é acessibilidade e foco, não
capacidade de desenhar. Se a acessibilidade virar requisito, aí a decisão é de arquitetura.

## Receita para mudar uma tela do desktop

1. Ache a função da tela e os tokens que ela usa.
2. Tire a captura de antes, em 960 × 600 e numa janela grande.
3. Mude com tokens. Cor nova entra no `theme.rs` com o seu teste de contraste.
4. Capture de novo com nomes compridos, ninguém, muita gente, sem conexão.
5. Navegue com Tab e Esc.
6. Veja a CPU com o app parado: não pode subir.
