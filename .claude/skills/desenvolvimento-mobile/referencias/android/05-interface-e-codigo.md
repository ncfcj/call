# Android: interface e código

Cor, tipografia, tamanho de toque e o tema do Material 3 ficam na skill `visual-e-usabilidade`. Aqui: como o Compose funciona, a arquitetura e o comportamento da tela diante do
sistema.

## Versões estáveis em 24/12/2026

Compose UI 1.13.1, Material 3 1.5.0, Activity 1.13.1, Lifecycle 2.11.1, Navigation 3 1.2.2, CameraX 1.7.0, Room 2.8.5, WorkManager 2.12.0, Core-Telecom 1.1.0,
Media3 1.11.2, Benchmark 1.5.0. [doc: A41] Plugin do Android para Gradle 9.5.3, com Gradle 9.6 e JDK 17. [doc: A42] Confira antes de usar; mudam a cada duas semanas.

## Como o Compose pensa

A tela é função do estado. Estado muda, o Compose roda de novo **só as funções que leram aquele estado**. Três fases por quadro:

```
Composição (o que mostrar) ──► Layout (tamanho e lugar) ──► Desenho (pintar)
```

Ler o estado na fase mais tarde possível pula as anteriores: um `offset { }` lido no layout não recompõe nada. É o ganho mais barato que existe. [doc: A26]

| Guardar | Com | Sobrevive a |
|---|---|---|
| Detalhe visual (menu aberto) | `remember` | recomposição |
| O que a pessoa digitou, posição | `rememberSaveable` | girar e morte do processo |
| Estado da tela | `ViewModel` com `StateFlow` | girar |
| Dado de verdade | camada de dados (banco, servidor, núcleo em Rust) | tudo |

Ouça com `collectAsStateWithLifecycle()`: para sozinho quando a tela sai de vista.

## Arquitetura

A recomendada pelo Google [doc: A25]: **tela** (Compose e `ViewModel`) sobre **dados** (repositórios), com camada de domínio só quando a regra se repete. O estado desce, o evento
sobe, e cada dado tem um dono.

- `ViewModel` não conhece `Context`, `View` nem outra tela.
- Evento de uma vez só (mostrar mensagem) vira estado que a tela marca como visto; canal de eventos perde ao girar.
- Injeção à mão serve para app pequeno. Hilt quando a montagem começar a doer.
- Módulos do Gradle quando o tempo de build ou o time pedir.

Com núcleo em Rust, a camada de dados é ele. Kotlin fica com a tela e o que é do Android (chaves, push, chamada, câmera). Não duplique regra dos dois lados.

## Corrotinas

- `Dispatchers.IO` para disco e rede, `Default` para conta pesada, `Main` só para a tela.
- **Função suspensa segura para a principal**: quem faz o trabalho troca de thread, não quem chama.
- Escopo com dono: `viewModelScope`, `lifecycleScope`. `GlobalScope` é vazamento.
- `CancellationException` precisa passar: `catch (e: Exception)` que a engole deixa o trabalho rodando.
- Chamada bloqueante do Rust dentro de corrotina não é cancelável: ofereça um cancelamento do lado de lá.
- `StateFlow` só guarda o último valor. Para evento que não pode se perder, `Channel`.

## A tela diante do sistema

| Assunto | Regra |
|---|---|
| **Borda a borda** | obrigatória com alvo 35 [doc: A39]. `enableEdgeToEdge()`, e respeite `WindowInsets.safeDrawing` |
| **Teclado** | `Modifier.imePadding()` e `adjustResize`. Teste com lista longa e campo no fim |
| **Voltar** | `BackHandler` ou `PredictiveBackHandler`; o gesto mostra para onde vai [doc: A40]. Não prenda a pessoa na tela |
| **Tela grande e dobrável** | decida pela largura da **janela** (`WindowSizeClass`), nunca pelo modelo. Com alvo 37, orientação travada é ignorada a partir de 600 dp [doc: A9] |
| **Girar no meio de uma chamada** | teste: a mídia não pode ser recriada com a tela |
| **Tela dividida** | duas telas ativas ao mesmo tempo; a câmera pode ir para a outra |
| **Fonte grande** | até 200%: altura mínima, nunca fixa |

## Listas

`LazyColumn` com `key` estável **e** `contentType`. Sem chave, inserir no topo recompõe tudo e perde a posição. Conversa: `reverseLayout = true`, para a última mensagem ficar presa
embaixo e o teclado empurrar certo. [prática]

## Avisos do sistema

Canal por tipo; `MessagingStyle` para conversa (com responder e atalho de conversa), `CallStyle` para chamada. Agrupe por conversa e use o mesmo identificador para atualizar em vez de
empilhar. Leu em outro aparelho? Remova. `PendingIntent` sempre `FLAG_IMMUTABLE`, menos o de responder.

## Sinais de código ruim

- `LaunchedEffect(Unit)` buscando dado que o `ViewModel` deveria ter.
- Objeto novo criado na composição e passado como chave.
- `ViewModel` expondo `MutableStateFlow`.
- `Context` da `Activity` guardado em objeto que vive mais que ela.
- Lógica de permissão espalhada: junte num lugar que devolva "tem", "explique antes" ou "negada de vez".
