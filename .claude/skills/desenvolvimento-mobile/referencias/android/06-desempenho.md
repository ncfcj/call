# Android: desempenho

O método está em [comum/04-desempenho.md](../comum/04-desempenho.md). Meça sempre em **aparelho real, versão de produção**: a de depuração roda o Compose várias vezes mais
devagar.

## Limites que a Play cobra

| Medida | Ruim a partir de | Por aparelho |
|---|---|---|
| Queda percebida pela pessoa | 1,09% das pessoas por dia | 8% num mesmo modelo |
| App não responde (ANR) percebido | 0,47% | 8% |
| Trava de CPU excessiva | 5% das sessões, em 28 dias | |

[doc: A28] Passou, a visibilidade na loja cai. A Play também passou a mostrar memória: num aparelho de 8 GB, o limiar é 2,25 GB à vista e 1,5 GB em serviço ou no fundo.

Fora da Play não há esse painel. O substituto: ler `ActivityManager.getHistoricalProcessExitReasons()` ao abrir, e registrar o motivo da última morte.

## Quadros

| Taxa | Prazo por quadro |
|---|---|
| 60 Hz | 16,7 ms |
| 90 Hz | 11,1 ms |
| 120 Hz | 8,3 ms |

Quadro lento passa de 16 ms; congelado, de 700 ms. [doc: A29] Ordem de ataque no Compose [doc: A26]:

1. **R8 ligado** e versão de produção. Resolve boa parte sozinho.
2. Leitura de estado adiada para o layout ou o desenho (`Modifier.offset { }`, `graphicsLayer { }`).
3. `key` e `contentType` nas listas.
4. Conta pesada fora da composição, ou em `remember(entrada)`.
5. `derivedStateOf` quando o estado muda muito e o resultado pouco ("passou do primeiro item?").
6. Nunca escreva num estado já lido na mesma composição: vira laço infinito.

Vídeo contínuo não passa pelo Compose: `SurfaceView`, com camada própria no compositor.

## Abertura

Fria: processo novo. Morna: a tela é refeita. Quente: só volta. Mire em até 1 s na fria, num aparelho intermediário [prática]; o Google considera **excessivo** 5 s, 2 s e 1,5 s. [doc: A31]

- Meça: `adb shell am start -S -W <pacote>/.MainActivity`, umas dez vezes, e use a mediana.
- Chame `reportFullyDrawn()` quando o conteúdo **de verdade** estiver na tela.
- Tire do `Application.onCreate` tudo o que não for do primeiro quadro. Cada biblioteca que se inicia sozinha por `ContentProvider` cobra aqui.
- Mostre o que está guardado no aparelho; a rede atualiza depois.
- **Perfil de base**: ~30% mais rápido na primeira abertura; o perfil de inicialização reorganiza o DEX e soma mais. [doc: A27] **Fora da Play o perfil pode só valer depois que o
  aparelho otimizar à noite**: não julgue pelo primeiro uso.

## Não travar a thread principal

ANR: 5 s sem responder ao toque, 5 s sem `startForeground()`, 10 s num `BroadcastReceiver` à vista. [doc: A30]

Causas de sempre: disco, rede, **trava segura por outra thread**, chamada de Binder lenta, chamada bloqueante ao código nativo. Com Rust: nenhuma função que faça rede, disco ou espere
uma trava longa pode ser chamada da principal. Ligue o `StrictMode` na versão de depuração.

## Memória

- A partir do Android 17 há **teto por app** (01). Vazar agora derruba, em vez de só deixar lento.
- Imagem decodificada: largura x altura x 4 bytes. Uma foto de 12 MP ocupa **48 MB** [conta]. Decodifique no tamanho da tela.
- `dumpsys meminfo <pacote>`: `Native Heap` é Rust e C++; `Dalvik Heap` é Kotlin; `Graphics` é imagem e superfície.
- LeakCanary na versão de depuração. Vazamento clássico: ouvinte registrado e nunca solto.
- Memória nativa: `heapprofd`, pelo Perfetto.
- `onTrimMemory`: solte cache de imagem ao sair de vista. App menor no fundo vive mais.

## Calor

`getThermalHeadroom(segundos)` prevê: 1,0 é o começo da limitação severa. Consulte no máximo a cada 10 s e **aja entre 0,85 e 0,95**, baixando resolução ou taxa de quadros antes que o
sistema corte. [doc: A32] Pode devolver `NaN`: aí use só `addThermalStatusListener`.

## Ferramentas

| Pergunta | Ferramenta |
|---|---|
| Onde foi o tempo deste quadro? | **Perfetto** (ui.perfetto.dev) |
| Piorou desde a versão passada? | **Macrobenchmark**, em aparelho real |
| Quais funções recompõem demais? | Layout Inspector; relatórios do compilador do Compose |
| CPU do código nativo | `simpleperf` |
| Memória | Memory Profiler, LeakCanary, `heapprofd` |
| Bateria | Power Profiler, `dumpsys batterystats` |
| Quadros, rápido | `dumpsys gfxinfo <pacote> framestats` |

Fixe as condições: brilho, bateria acima de 50%, fora da tomada, aparelho frio, mesma rede. O aparelho quente mede outra coisa.
