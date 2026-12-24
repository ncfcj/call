# iOS: desempenho

O método está em [comum/04-desempenho.md](../comum/04-desempenho.md). Meça em **aparelho real, versão Release**, e no modelo mais antigo que você promete atender. O simulador usa a CPU do Mac:
não mede nada.

## Fluidez

| Medida | Bom | Atenção | Crítico |
|---|---|---|---|
| Engasgo ao rolar (tempo perdido por segundo) | até **10 ms/s** | perto de 25 | 50 ou mais |
| Resposta a um toque | abaixo de **100 ms** | | travamento acima de 250 ms |

[doc: I18, I19] Prazo do quadro: 16,7 ms em 60 Hz e **8,3 ms em 120 Hz** (ProMotion).

Dois tipos de engasgo, com remédios diferentes [doc: I19]:

- **Na entrega (*commit*)**: seu código demorou na thread principal. Remédio: menos trabalho, menos camadas, imagem já decodificada.
- **No desenho (*render*)**: a GPU penou. Remédio: menos sombra sem caminho definido, máscara, desfoque e transparência empilhada.

## SwiftUI

O instrumento **SwiftUI** marca em laranja todo `body` acima de 0,5 ms e em vermelho acima de 1 ms, e mostra **a causa** de cada atualização. [doc: I44] Ordem de ataque:

1. `@Observable` no lugar de `ObservableObject`.
2. Conta fora do `body`, com resultado guardado.
3. Quebre a tela em partes menores: cada uma depende de menos.
4. Não guarde fechamento em `View` se der para guardar o resultado.
5. `List` ou `LazyVStack` com `id` estável.
6. Mudança de geometria só acima de um limiar.

Vídeo e medidor de voz não passam pelo `body`: camada própria.

## Abertura

O sistema mostra a tela de abertura até o seu primeiro quadro. A meta conhecida é **400 ms** até ele. [prática, da Apple em WWDC] O que pesa [doc: I20]:

- **Bibliotecas dinâmicas demais**: junte (*mergeable libraries*) ou ligue estático.
- **Código que roda antes do `main`**: inicializadores estáticos e `+load`.
- Trabalho em `didFinishLaunching` que pode esperar o primeiro quadro.
- Leitura síncrona de banco ou Chaves.

## Não travar a principal

O cão de guarda encerra o app que não abre, não volta ou não vai ao fundo a tempo, com `0x8badf00d`; o exemplo da Apple para criar a cena é cerca de 20 s. [doc: I23] Causas: rede síncrona,
`sync` para fila ocupada, trava segura por outra thread, chamada bloqueante do Rust.

## Memória

- Não há disco de troca como no computador: página **suja** fica na RAM (o sistema a comprime). Conta o que você escreveu, não o que mapeou. [doc: I21]
- O teto por app **não é publicado** e varia com o aparelho. `os_proc_available_memory()` diz quanto falta.
- Imagem: largura x altura x 4. Reduza ao **decodificar** (`CGImageSourceCreateThumbnailAtIndex`), não depois.
- `autoreleasepool` em laço que cria muitos objetos de Objective-C.
- Relatório de *jetsam*: `per-process-limit` é culpa sua; `vm-pageshortage`, do aparelho cheio. O número é de páginas: multiplique por 16 KB. [doc: I22]
- App magro no fundo é encerrado por último.

## Calor e bateria

`ProcessInfo.thermalState`: em `serious`, corte CPU, GPU, disco e quadros por segundo; em `critical`, o mínimo, e pare a câmera. [doc: I24, I25] Verifique também
`isLowPowerModeEnabled`, que pode limitar a tela a 60 Hz.

Use classes de qualidade (`.userInitiated`, `.utility`, `.background`): o sistema escolhe o tipo de núcleo por elas. Thread do Rust nasce **sem** classe: defina, ou a de áudio disputa com a
de limpeza. [prática]

## Ferramentas

| Pergunta | Ferramenta |
|---|---|
| Onde foi o tempo? | Instruments: Time Profiler, com *Hangs* e *Hitches* |
| Por que esta tela atualizou? | Instruments: SwiftUI |
| Quem segura a memória? | Memory Graph, Allocations, Leaks |
| Consumo | Power Profiler; Xcode Organizer com dados de quem usa |
| Piorou? | `XCTMetric` em teste de interface, no mesmo aparelho |
| Em produção | **MetricKit** e Organizer |
| Marcar seu trecho | `OSSignposter`: aparece na linha do tempo |
| Rede ruim | Network Link Conditioner, nas configurações de desenvolvedor do iPhone |
