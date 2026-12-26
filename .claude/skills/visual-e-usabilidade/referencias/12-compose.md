# 12. Jetpack Compose e Material 3 (Android)

O app do Call usa Compose com Material 3, pela BOM **2025.12.00**, `minSdk` 29 e `targetSdk` 36 (24/12/2026).
Hardware, permissões, ciclo de vida, bordas da tela e teclado do sistema: skill `desenvolvimento-mobile`.

## Versões

O Material 3 estável é o **1.5.0**, de 18/11/2026; o 1.6 está em alfa. Subir do 1.4 muda coisas visíveis, como
a caixa de seleção recalibrada, os deslizantes com interface nova e a folha de baixo, que não remove mais
sozinha a posição parcial. `ButtonGroup` e `SplitButton` ficaram estáveis; `LoadingIndicator` continua
experimental. [produto: notas de versão] **Não suba a BOM junto com uma mudança de visual:** são dois motivos
para a tela mudar.

## Três jeitos de ter o seu tema

| Caminho | Quando | Risco |
|---|---|---|
| **Preencher o `MaterialTheme`** com as suas cores, fontes e formas | quase sempre; é o que o Call faz | papel esquecido fica com a cor padrão roxa |
| **Estender** com um `CompositionLocal` | há papéis que o Material não tem (falando, na chamada) | dois lugares para cor: documente |
| **Trocar tudo** | o desenho não cabe no Material | componentes do Material passam a pegar valores errados; cada um precisa de invólucro |

[produto: Android, "Custom design systems"] Recomendação: preencher **e** estender.

```kotlin
@Immutable
data class StateColors(val speaking: Color, val warning: Color)

val LocalStateColors = staticCompositionLocalOf<StateColors> {
    error("CallTheme não foi aplicado")
}

@Composable
fun CallTheme(content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalStateColors provides StateColors(Speaking, Warning)) {
        MaterialTheme(colorScheme = scheme, typography = type, shapes = shapes, content = content)
    }
}
```

O trecho segue a documentação e não foi compilado aqui. O padrão com `error(...)` faz a tela sem tema falhar no
teste, em vez de sair com a cor errada.

## Dos nossos papéis para os do Material

| `paletas.json` | `ColorScheme` |
|---|---|
| `fundo`, `texto` | `background` e `surface`; `onBackground` e `onSurface` |
| `atenuado` | `onSurfaceVariant` |
| `painel` | `surfaceContainerLow` e `surfaceContainer` |
| `elevado` | `surfaceContainerHigh` |
| `realce` | `surfaceContainerHighest`, `secondaryContainer` |
| `destaque`, `sobre_destaque` | `primary`, `onPrimary` |
| `borda_campo`, `divisoria` | `outline`, `outlineVariant` |
| `perigo`, `perigo_cheio`, `sobre_perigo` | `error`; `errorContainer`, `onErrorContainer` |
| `falando`, `aviso` | extensão própria |

Defina **todos** os papéis usados. Um teste pode comparar o esquema com `darkColorScheme()` e listar o que ficou
igual ao padrão.

**`primary` serve de fundo e de texto** no Material: o botão cheio usa como fundo, o `TextButton` usa como letra.
Numa paleta em que `destaque` e `destaque_texto` diferem, ou o de texto vai em `primary` (como o Call faz com
o `accentText`) ou o botão de texto recebe cor própria.

**Cor dinâmica** (a paleta tirada do papel de parede, Android 12+): agrada quem gosta, e apaga a identidade. Se
houver, opcional e desligada. As cores de estado não podem mudar com ela.

## Tipografia e formas

Passe `Typography` com a fonte da casa em todos os estilos. Esquecer um deixa Roboto no meio. `Shapes` controla o
raio por tamanho. Tamanhos de texto em `sp`, sempre.

## Toque

- **48 × 48 dp** em tudo que se toca. Botão de ícone, caixa e interruptor do Material já garantem. No próprio, use
  `minimumInteractiveComponentSize()` **antes** dos modificadores de tamanho; ele reserva espaço, não estende o
  toque. [produto]
- Um estudo de uso com o polegar recomenda 9,2 mm para toque único e 9,6 mm para toques em série, como digitar.
  [estudo: Parhi et al., 2006] 48 dp dá cerca de 7,6 mm: nas ações mais importantes, passe disso. [conta]
- Numa observação de 1.333 pessoas na rua, das 780 que tocavam a tela, 49% usavam uma mão só, 36% apoiavam com a
  outra, 15% usavam as duas. [estudo: Hoober, 2013; celulares eram menores] Ação frequente embaixo; perigosa e
  rara, em cima.
- Não existe mouse em cima. O que dependia dele precisa de outro caminho.
- Pressão longa é atalho, não o único caminho.

## Componentes do Material: quando sim

| Peça | Use | Não use |
|---|---|---|
| Barra de baixo | 3 a 5 destinos principais, com rótulo | ações |
| Botão flutuante | **a** ação da tela | várias ações, tela sem ação clara |
| Folha de baixo | opções sobre um item | formulário longo |
| `Snackbar` | desfazer, falha em segundo plano | erro que exige decisão |
| Diálogo | confirmação sem volta | escolha com muitas opções |
| `ListItem` ou a `Line` do Call | listas | misturar as duas |

## Acessibilidade

- `contentDescription` no ícone que age; `null` no que enfeita.
- `onClickLabel` diz o que o toque faz: "Abrir a conversa".
- Linha com várias partes: `semantics(mergeDescendants = true)`, para ser lida de uma vez.
- Título: `semantics { heading() }`. Queda de conexão: `liveRegion = LiveRegionMode.Polite`.
- O Call já faz isso em `Parts.kt`. Peça nova segue o mesmo molde, com `Avatar` sem fala própria.

## Prévia e teste

- `@Preview` para cada estado, com claro e escuro, letra a 200% e tela estreita.
- `@PreviewFontScale` e `@PreviewLightDark` já trazem as variações. Pedem a dependência `ui-tooling-preview`, que o app
  ainda não tem.
- Captura em teste: o projeto usa Robolectric com desenho nativo, e serve para comparar antes e depois sem
  emulador.
- Depois, num celular de verdade: ao sol, com uma mão, com o teclado aberto.
