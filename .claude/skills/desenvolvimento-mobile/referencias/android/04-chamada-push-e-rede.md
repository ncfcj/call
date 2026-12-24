# Android: chamada, push e rede

Codec, eco e qualidade: `transmissao-multimidia`. ICE e NAT: `fundamentos-de-rede`.

## Push (FCM)

Duas formas de mandar hoje:

| | `android` (v1, em uso) | `android_v2` (prévia, antes da versão final) |
|---|---|---|
| Urgência | campo `priority: high` ou `normal` | pelo tipo: `remote_notification` ou `background_sync` |
| No app | `onMessageReceived` | `onNotificationReceived` (até 20 s, senão aparece o aviso reserva) |
| Situação em 12/2026 | a escolha para produção | biblioteca em teste antecipado (`26.1.0-eap01`), regras podem mudar [doc: A15] |

O Google já recomenda planejar a ida para a v2. [doc: A14] Isole o envio num módulo do servidor para a troca ficar pequena.

Regras que fazem o push chegar:

1. **Alta prioridade só para o que aparece na tela.** O FCM olha 7 dias, por instalação: se os avisos urgentes não viram aviso visível, são rebaixados. [doc: A14]
2. Mostre o aviso **primeiro**; complete depois. O tempo em `onMessageReceived` é de segundos e a rede pode não estar pronta.
3. Mensagem **só com dados** (`data`) passa pelo seu código; com `notification` e app no fundo, o sistema desenha sozinho.
4. Avisos desligados pela pessoa também levam ao rebaixamento. Confira `areNotificationsEnabled()`.
5. Desde o Android 13, avisar exige a permissão `POST_NOTIFICATIONS`. Peça depois de um motivo claro.
6. "Forçar parada" nas configurações corta o push até a pessoa abrir o app.
7. Meça: compare `getPriority()` com `getOriginalPriority()`.

**Canais** separam os tipos (Mensagens, Chamadas). A importância é escolhida **uma vez**; depois só a pessoa muda. Escolha errado e será preciso criar outro canal.

## Receber uma chamada

```
push alto ──► onMessageReceived ──► CallsManager.addCall (Core-Telecom)
                                        │ em até 5 s
                                        ▼
                              aviso CallStyle ──► serviço phoneCall
                                        │ toque em "Atender" (exceção que libera o microfone)
                                        ▼
                        serviço phoneCall + microphone ──► áudio
```

- **Core-Telecom** (`androidx.core:core-telecom`, 1.1) é o caminho para app de voz com tela própria. [doc: A12] Ele dá: convivência com a ligação da operadora, botão do fone,
  relógio e carro, prioridade do processo e troca de saída de som.
- **Não misture** com `AudioManager.setCommunicationDevice` ou `startBluetoothSco`: o documento avisa que quebra o áudio. Troque a saída por `requestEndpointChange`.
- As respostas pedidas pelo sistema (atender, pausar) têm **5 s**.
- **Tela cheia no bloqueio**: `USE_FULL_SCREEN_INTENT`. Na Play, só app de chamada ou alarme a recebe; fora dela, começa ligada, e a pessoa pode tirar. [doc: A13] Verifique com
  `canUseFullScreenIntent()`; sem ela, aparece um aviso no topo por 60 s, com os botões.
- Atendeu em outro aparelho ou cancelou: mande o push de "parou de tocar", com validade curta.
- Validade do push de chamada = o que resta do toque.

## Manter a chamada viva

- Serviço `phoneCall` com `microphone` (e `camera` só quando ligada).
- Tela apagada: pare de decodificar vídeo. Perto do rosto: `PROXIMITY_SCREEN_OFF_WAKE_LOCK`.
- Bluetooth com microfone usa perfil de chamada: o som **de entrada e saída** perde qualidade. Aparelhos com LE Audio melhoram. Avise em vez de tratar como defeito.
- Janela flutuante (*picture-in-picture*) para vídeo ao sair do app.
- **Android 17**: áudio iniciado ou retomado no fundo sem serviço válido falha **calado**. Se a voz "some sem erro", comece por aqui. [doc: A10]

## Rede

- `registerDefaultNetworkCallback` avisa da troca. `onAvailable` diz que há rede; **`NET_CAPABILITY_VALIDATED`** diz que há internet.
- Trocar de rede: abra o socket novo na rede nova. Para sair por uma rede específica, `Network.bindSocket()`.
- `isActiveNetworkMetered()` antes de vídeo.
- TLS só, por configuração de segurança de rede. `usesCleartextTraffic` está a caminho de sair. [doc: A10]
- Biblioteca de TLS em Rust que consulta o verificador do sistema (`rustls-platform-verifier`) precisa do contexto do app ao iniciar. [nosso]

### Rede local e o alvo 37

Falar com IP da mesma rede exige `ACCESS_LOCAL_NETWORK` (grupo "aparelhos por perto") com alvo 37: conectar, **aceitar**, mandar e **receber** UDP. O DNS local é exceção.
Com alvo 36, a permissão `INTERNET` ainda basta, e **não** peça a nova. [doc: A11]

Isso atinge servidor em casa, impressora, TV e **candidatos locais do ICE**. O plano:

1. Fique no alvo 36 enquanto der (fora da Play, ou até ela exigir 37).
2. Ao subir: declare, e peça **só quando** o caminho pela internet falhar ou a função for local. Quem nega continua com o caminho público.
3. Teste os dois ramos. No Android 16 dá para simular: `adb shell am compat enable RESTRICT_LOCAL_NETWORK <pacote>` e reinicie.
