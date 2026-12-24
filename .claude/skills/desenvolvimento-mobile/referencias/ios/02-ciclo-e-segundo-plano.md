# iOS: ciclo de vida e segundo plano

## Estados

```
Não roda ─► Inativo ─► Ativo ─► Inativo ─► Segundo plano ─► Suspenso ─► (encerrado sem aviso)
                                            segundos          parado na memória
```

- Suspenso: **nenhum código roda**; sockets podem ser recuperados pelo sistema. Ao voltar, supere a conexão antiga: abra outra.
- O encerramento não avisa. Salve ao sair do ativo, e melhor ainda, ao mudar.
- Cada **cena** (janela) tem o próprio ciclo. No SwiftUI, `scenePhase`. [doc: I38]
- Bloquear a tela, central de controle e ligação deixam o app *inativo*: não derrube nada aí. Só reaja a *segundo plano*.

## A regra que encerra a discussão

Não há forma geral de rodar continuamente, de tempos em tempos ou numa hora marcada. [doc: I1] E se a pessoa **arrasta o app para fora** dos recentes, o sistema não o abre mais no fundo até
ela abrir de novo. A exceção relevante é o push de chamada (PushKit). Projete a partir daqui, e o resto se simplifica.

## As formas que existem

| Preciso de | Use | Limite |
|---|---|---|
| Terminar o que comecei | `beginBackgroundTask` | ~30 s para o **app todo**; não encerrou, morre com `0x8badf00d` [doc: I2] |
| Atualizar de vez em quando | `BGAppRefreshTask` | o sistema escolhe a hora, conforme o uso; pode nunca vir |
| Trabalho pesado, sem pressa | `BGProcessingTask` | geralmente à noite, carregando |
| Trabalho longo que a pessoa pediu agora | `BGContinuedProcessingTask` (iOS 26) | começa com o app à vista; mostra progresso; ela pode cancelar [doc: I4] |
| Baixar ou enviar arquivo | `URLSession` de segundo plano | roda **fora do app**; aceita só arquivo e tarefa simples |
| Mostrar algo novo | push visível, com extensão se precisar completar | segundos |
| Acordar sem mostrar | push de fundo (`content-available`) | prioridade 5, sem garantia; uma guardada por app [doc: I40] |
| Chamada chegando | PushKit | **obriga** a mostrar a chamada (04) |
| Som, chamada | modo `audio` ou `voip` | enquanto houver áudio de verdade |
| Localização | modo `location` | com indicador na tela |
| Bluetooth | `bluetooth-central` | ~10 s por evento (03) |
| Capturar a tela | `screen-capture` (iOS 27) | [doc: I3, I11] |

`beginBackgroundTask`: chame **antes** de começar, trate o fim do prazo e encerre em todo caminho.

**Não abuse do modo de áudio** tocando silêncio para continuar vivo: é motivo de recusa [doc: I30, item 2.5.4] e gasta bateria.

## Conexão com o servidor

O padrão para app de conversa:

1. App ativo: WebSocket aberto.
2. Foi para o segundo plano: termine o que envia, **feche de propósito**. Conexão que o sistema mata sozinha deixa a pessoa "online" no servidor.
3. No fundo: push.
4. Voltou: conecte, peça o que mudou **desde o último número**, e só então mostre como atualizado.
5. Em chamada: o modo `voip` com áudio ativo mantém tudo aberto.

## Quando o app some

| Motivo | Como aparece |
|---|---|
| Falta de memória (*jetsam*) | relatório `JetsamEvent`, sem relatório de quebra comum [doc: I22] |
| Demorou para abrir, voltar ou ir ao fundo | `0x8badf00d` (*watchdog*) [doc: I23] |
| A pessoa arrastou | nada |
| Segurou arquivo travado ao suspender | `0xdead10cc`: comum com SQLite em App Group |

Colete por **MetricKit**: entrega relatórios de quebra, travamento e saída do aparelho real, sem biblioteca de terceiros.
