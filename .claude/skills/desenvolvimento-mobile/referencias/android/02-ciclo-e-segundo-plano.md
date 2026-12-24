# Android: ciclo de vida e segundo plano

## Quem morre primeiro

O sistema classifica o processo pelo componente mais importante que ele tem ativo. [doc: A2]

| Classe | Exemplo | Risco |
|---|---|---|
| Primeiro plano | tela em uso; `BroadcastReceiver` executando | último recurso |
| Visível | serviço em primeiro plano; tela atrás de um diálogo | muito baixo |
| Serviço | `startService()` comum | médio; depois de uns 30 min pode ser rebaixado |
| Em cache | tela que saiu de vista | **alto**, a qualquer momento, sem aviso |

Não existe "ao fechar o app". `onDestroy` pode não rodar. O último lugar garantido para salvar algo é o `onStop`, e o melhor é salvar quando muda.

`Activity`: `onCreate → onStart → onResume → [em uso] → onPause → onStop → onDestroy`. Girar recria a tela, a menos que o app trate a mudança. `ViewModel` sobrevive a girar,
não à morte do processo; `rememberSaveable` e `SavedStateHandle` sobrevivem aos dois, com até 50 KB. [doc: A46]

## O que o sistema tira de você no fundo

- **Congelado**: em cache, o processo para de receber CPU. A conexão morre do outro lado sem você saber. Por isso WebSocket só com o app à vista ou em serviço.
- **Doze** (sem carregador, parado, tela apagada): sem rede, sem trabalho agendado, ignora trava de CPU, com janelas de manutenção cada vez mais raras. [doc: A6] Escapam:
  push de prioridade alta e alarme de relógio. Alarme "mesmo em Doze": no máximo um a cada nove minutos.
- **Cotas por uso do app** [doc: A7]:

| Faixa | Trabalho comum | Expresso | Alarmes | Rede no fundo |
|---|---|---|---|---|
| Ativo | 20 min por hora | 30 min por dia | sem limite | sim |
| Uso frequente (*working set*) | 10 min a cada 4 h | 15 min por dia | 10 por hora | sim |
| Frequente | 10 min a cada 12 h | 10 min por dia | 2 por hora | sim |
| Raro | 10 min por dia | 10 min por dia | 1 por hora | **não** |
| Restrito | uma vez por dia, até 10 min | 5 min por dia | 1 por dia | **não** |

Cai na faixa restrita o app sem uso por 8 dias (Android 13 ou mais novo; antes, 45). [doc: A8] Desde o Android 13, a faixa não limita a quantidade de push de alta prioridade.

## Que ferramenta usar

```
A pessoa está olhando?
├─ sim → corrotina no escopo da tela, ou no escopo do app se não pode parar com ela
└─ não, ou pode sair no meio:
     ├─ o servidor é que sabe a hora?            → push (04)
     ├─ pode esperar minutos ou horas?           → WorkManager
     ├─ é envio ou download pedido por ela?      → trabalho iniciado pelo usuário (user-initiated data transfer)
     ├─ é curto, até 3 min, e não pode parar?    → serviço shortService
     ├─ é contínuo e ela percebe (chamada, música, navegação)? → serviço em primeiro plano, do tipo certo
     └─ é hora exata pedida por ela (despertador)? → alarme exato
```

É a árvore do guia oficial [doc: A44]. Se nada encaixa, o sistema está dizendo que não quer isso no fundo: mude a funcionalidade, não procure truque.

## Serviço em primeiro plano

Mostra um aviso fixo e, em troca, o processo continua. Desde o Android 14 cada um declara **tipo** e permissão. [doc: A3]

| Tipo | Precisa de | Limite |
|---|---|---|
| `phoneCall` | `MANAGE_OWN_CALLS` | não declarado |
| `microphone`, `camera` | a permissão concedida **e o app visível ao iniciar** | não declarado |
| `mediaPlayback` | nada além da declaração | não declarado |
| `mediaProjection` | consentimento da pessoa **antes** de iniciar | não declarado |
| `connectedDevice` | permissão de Bluetooth, NFC, USB ou rede | não declarado |
| `location` | permissão de localização | não declarado |
| `dataSync`, `mediaProcessing` | nada | **6 h a cada 24 h**, com alvo 35 [doc: A5] |
| `shortService` | nada | ~3 min |

Regras que derrubam o app quando esquecidas:

1. `startForegroundService()` obriga a chamar `startForeground()` em 5 s. [doc: A30]
2. **Do fundo não se inicia**, salvo exceções: push de alta prioridade, toque em aviso ou widget, alarme exato, boot, sobreposição visível. [doc: A4] Confira
   `getPriority()`: push rebaixado perde a exceção e lança `ForegroundServiceStartNotAllowedException`.
3. **Microfone, câmera e localização** são permissões *enquanto em uso*. Iniciado do fundo, o serviço não os enxerga, e `checkSelfPermission` **diz que sim** mesmo assim.
   [doc: A4] Toque num aviso é exceção: é assim que atender a ligação funciona. **Push urgente não é**: ele deixa iniciar o serviço, mas não dá o microfone.
4. Com vários tipos, passe só os que está usando agora: `camera` entra quando a câmera liga.
5. `onTimeout` precisa encerrar o serviço.

**A pessoa arrastou o app dos recentes no meio da chamada.** O serviço em primeiro plano continua, a menos que o manifesto diga `stopWithTask="true"`; ele recebe `onTaskRemoved()`. Decida de
propósito: manter a chamada (o aviso com "Desligar" fica) ou encerrá-la, saindo dela **direito** no servidor. Alguns fabricantes matam o processo assim mesmo: teste em cada marca do grupo. [prática]
No iPhone não há escolha: arrastar encerra o app, e a chamada junto.

## Trava de CPU (*wake lock*)

Só quando nada acima serve, **sempre com tempo limite**, solta em `finally`. A Play conta como excessivo passar de **2 h em 24 h** com o app no fundo; acima de 5% das
sessões em 28 dias, a visibilidade do app na loja cai. [doc: A33] Áudio, localização e `JobScheduler` não entram na conta.

## Pedir para sair da economia de bateria

A Play só aceita se a função principal quebra sem isso, e app de conversa que pode usar FCM **não** é caso aceito. [doc: A6] Primeiro faça o push direito.
