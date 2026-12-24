# iOS: interface e código

Cor, tipografia e tamanho de toque ficam na `visual-e-usabilidade`. Aqui: como o SwiftUI e o Swift funcionam, e o comportamento diante do sistema.

## SwiftUI ou UIKit

App novo: **SwiftUI**, com UIKit nas peças em que ele ainda ganha, por `UIViewRepresentable`: vídeo em `AVSampleBufferDisplayLayer`, lista de conversa muito longa, editor de texto rico.
A mistura é normal, não derrota.

## Como o SwiftUI pensa

A tela é função do estado. O sistema monta um grafo: cada `body` depende **do que leu**. Mudou, roda de novo.

| Guardar | Com |
|---|---|
| Detalhe visual da própria tela | `@State` (privado) |
| Repassar para o filho alterar | `@Binding` |
| Modelo do app | classe `@Observable`, guardada em `@State` de quem a criou |
| Coisas de todos | `@Environment` |
| Posição ao reabrir | `@SceneStorage` |

- **`@Observable`** acompanha **propriedade por propriedade**: muda uma, só atualiza quem a leu. `ObservableObject` avisa todo mundo. Migrar costuma ser o maior ganho. [doc: I44]
- **Identidade**: `ForEach` com `id` estável, nunca o índice. `if` que troca de ramo cria outra tela e perde o estado.
- `.task { }` nasce e morre com a tela, e já cancela. `.task(id:)` recomeça quando a entrada muda.
- `body` não faz trabalho: nada de formatar data, ordenar lista ou ler disco. [doc: I44]

## Arquitetura

As mesmas regras de [comum/03](../comum/03-arquitetura-e-estado.md): estado desce, evento sobe, um dono por dado. Um modelo `@Observable` por tela com estado complexo, e tela simples fala direto
com a camada de dados. Não importe o `ViewModel` do Android por hábito.

Com núcleo em Rust: um `actor` em Swift guarda o objeto do núcleo e publica retratos para um modelo `@Observable` na principal.

## Concorrência (Swift 6)

O compilador prova que não há disputa de dados. O caminho atual [doc: I39]:

- Módulo da tela com **isolamento padrão na principal** (opção do Swift 6.2, ligada em projeto novo do Xcode).
- Saia dela **de propósito**: `@concurrent` numa função pesada, `actor` para estado compartilhado.
- Entre isolamentos só passa o que é `Sendable`: prefira `struct`.
- **`actor` é reentrante**: depois de cada `await`, o estado pode ter mudado. Verifique de novo.
- Nunca bloqueie a tarefa com semáforo: a reserva de threads é do tamanho dos núcleos, e trava tudo.
- `@unchecked Sendable` só com a trava à vista e um comentário.
- **Fora** do modelo: callback de áudio. Ali nada de `actor`, `await` ou alocação.

Memória é por **contagem de referências**: fechamento guardado com `[weak self]`; `delegate` sempre `weak`. Ciclo entre dois objetos nunca é solto.

## A tela diante do sistema

| Assunto | Regra |
|---|---|
| **Área segura** | conteúdo respeita, fundo atravessa (`ignoresSafeArea`). Ilha, cantos e barra inferior mudam por modelo |
| **Teclado** | o SwiftUI desvia sozinho; `scrollDismissesKeyboard`. Confira campo no fim da lista |
| **Voltar** | gesto da borda esquerda sempre funciona com `NavigationStack`. Esconder a barra de navegação costuma matá-lo |
| **iPad e janelas** | tamanho qualquer, ao vivo. Decida pela classe de tamanho e largura, não pelo aparelho |
| **Várias cenas** | duas janelas do mesmo app: estado global de tela quebra |
| **Texto grande** (*Dynamic Type*) | estilos de texto do sistema; teste no maior tamanho de acessibilidade |
| **Visual do iOS 26 em diante** | barras e botões do sistema já vêm no estilo novo. Com o SDK 27 não há como adiar [terceiro: I41] |

## Live Activity e widgets

Bons para o que acontece **agora**: chamada em curso, envio. Atualiza por push ou pelo app, sem código contínuo; relógio e contagem usam textos que o sistema anima. Até 8 h ativa. [prática]

## Avisos do sistema

Peça a permissão depois de um motivo. Categorias com ações (responder, marcar como lida). `threadIdentifier` por conversa. Número no ícone vem do **servidor**, para não errar com vários
aparelhos. Nível *time sensitive* só para o que é mesmo urgente.

## Sinais de código ruim

- `AnyView` em lista, `GeometryReader` onde um alinhamento bastava.
- `DispatchQueue.main.async` espalhado para calar o compilador.
- `Task { }` solta em botão, sem dono e sem cancelamento.
- `!` fora de teste; `try?` que esconde o erro de áudio ou de chaves.
- Singleton mutável acessado de várias threads.
