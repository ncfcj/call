# Bibliografia

Consultas entre 23 e 24/12/2026. **Lido**: página ou trecho consultado nesta pesquisa. **Referência**: obra ou página conhecida da área, indicada para estudo, não relida aqui. Salvo indicação, tudo
nas listas A e I foi lido. A página do Android em português costuma estar atrasada: leia em inglês.

Dica: a documentação da Apple abre em texto puro quando se põe `.md` no fim do endereço.

## Por onde começar

1. Android: guia de arquitetura (A25), depois trabalho em segundo plano (A44) e desempenho do Compose (A26).
2. iOS: o texto do Quinn sobre segundo plano (I1), depois travamentos (I18) e desempenho do SwiftUI (I44).
3. Os dois: o estudo da cauda do rádio (C1) e o MASVS da OWASP (C14).
4. Som em tempo real: guia do Oboe (A16) e, para iOS, o modo de voz (I10).

## Android

Endereços sem domínio são de `https://developer.android.com`.

| | Página | Assunto |
|---|---|---|
| A1 | /guide/platform | camadas do sistema |
| A2 | /guide/components/activities/process-lifecycle | quem morre primeiro |
| A3 | /develop/background-work/services/fgs/service-types | tipos de serviço em primeiro plano |
| A4 | /develop/background-work/services/fgs/restrictions-bg-start | iniciar do fundo |
| A5 | /develop/background-work/services/fgs/timeout | limite de 6 h |
| A6 | /training/monitoring-device-state/doze-standby | Doze |
| A7 | /topic/performance/power/power-details | cotas por faixa |
| A8 | /topic/performance/appstandby | faixas de uso |
| A9 | /about/versions/17/behavior-changes-17 | Android 17, alvo 37 |
| A10 | /about/versions/17/behavior-changes-all | Android 17, todos os apps |
| A11 | /privacy-and-security/local-network-permission | rede local |
| A12 | /develop/connectivity/telecom/selfManaged | Core-Telecom |
| A13 | https://source.android.com/docs/core/permissions/fsi-limits | aviso em tela cheia |
| A14 | https://firebase.google.com/docs/cloud-messaging/android-message-priority | prioridade do FCM |
| A15 | https://firebase.google.com/docs/cloud-messaging/send/v2-api | FCM `android_v2`, prévia |
| A16 | /games/sdk/oboe/low-latency-audio | som de baixa latência |
| A17 | /ndk/guides/audio/aaudio/aaudio | AAudio |
| A18 | /media/camera/choose-camera-library | CameraX, Camera2 ou intenção |
| A19 | https://source.android.com/docs/core/media/low-latency-media | decodificar com baixa latência |
| A20 | /develop/sensors-and-location/sensors/sensors_overview | sensores |
| A21 | /develop/connectivity/bluetooth/ble/background | Bluetooth LE no fundo |
| A22 | /media/grow/media-projection | captura de tela |
| A23 | /ndk/guides/jni-tips | JNI |
| A24 | /guide/practices/page-sizes | páginas de 16 KB |
| A25 | /topic/architecture | arquitetura |
| A26 | /develop/ui/compose/performance/bestpractices | desempenho do Compose |
| A27 | /topic/performance/baselineprofiles/overview | perfil de base |
| A28 | /topic/performance/vitals | limites da Play |
| A29 | /topic/performance/vitals/render | quadros lentos |
| A30 | /topic/performance/vitals/anr | app não responde |
| A31 | /topic/performance/vitals/launch-time | abertura |
| A32 | /games/optimize/adpf/thermal | calor |
| A33 | /topic/performance/vitals/excessive-wakelock | trava de CPU |
| A34 | /privacy-and-security/keystore | Keystore |
| A35 | /google/play/integrity/overview | Play Integrity |
| A36 | /google/play/requirements/target-sdk | alvo exigido |
| A37 | /blog/posts/android-developer-verification-2027 | verificação de desenvolvedor, 19/11/2026 |
| A38 | https://support.google.com/googleplay/android-developer/answer/14151465 | 12 testadores por 14 dias |
| A39 | /develop/ui/views/layout/edge-to-edge | borda a borda |
| A40 | /guide/navigation/custom-back/predictive-back-gesture | gesto de voltar |
| A41 | /jetpack/androidx/versions/stable-channel | versões estáveis |
| A42 | /build/releases/gradle-plugin | plugin do Android para Gradle |
| A43 | /training/location/background | localização no fundo |
| A44 | /develop/background-work/background-tasks | que ferramenta usar |
| A45 | https://support.google.com/googleplay/android-developer/answer/13327111 | apagar a conta |
| A46 | /guide/components/activities/parcelables-and-bundles | limite do Binder |
| A47 | /jetpack/androidx/releases/security | `security-crypto` desaconselhada |
| A48 | /developer-verification/guides/faq | verificação: taxas, `adb` e fluxo avançado |
| A49 | https://support.google.com/android-developer-console/answer/17131204 | conta limitada, grátis |

## iOS

Endereços sem domínio são de `https://developer.apple.com`.

| | Página | Assunto |
|---|---|---|
| I1 | /forums/thread/685525 | limites do segundo plano, por engenheiro da Apple |
| I2 | /forums/thread/85066 | `beginBackgroundTask` |
| I3 | /documentation/xcode/configuring-background-execution-modes.md | modos de fundo |
| I4 | /documentation/backgroundtasks/performing-long-running-tasks-on-ios-and-ipados.md | tarefa longa, iOS 26 |
| I5 | /documentation/pushkit/responding-to-voip-notifications-from-pushkit.md | push de chamada |
| I6 | /forums/thread/816211 | `mustReport`, iOS 26.4 |
| I7 | /documentation/livecommunicationkit.md | LiveCommunicationKit |
| I8 | /videos/play/wwdc2026/226 | migrar do CallKit |
| I9 | /documentation/avfaudio/handling-audio-interruptions.md | interrupção de áudio |
| I10 | /documentation/avfaudio/avaudiosession/mode-swift.struct/voicechat.md | modo de voz |
| I11 | /documentation/screencapturekit/capturing-screen-content-on-ios.md | captura de tela no iOS 27 |
| I12 | /forums/thread/831465 | fim da extensão de transmissão |
| I13 | /forums/thread/848245 | som de outros apps em silêncio: relato **sem resposta** da Apple |
| I14 | /library/archive/documentation/NetworkingInternetWeb/Conceptual/CoreBluetooth_concepts/CoreBluetoothBackgroundProcessingForIOSApps/PerformingTasksWhileYourAppIsInTheBackground.html | Bluetooth no fundo; arquivado, mas ainda a referência |
| I15 | /videos/play/wwdc2021/10158 | codificação de baixa latência |
| I16 | /documentation/technotes/tn3179-understanding-local-network-privacy.md | rede local |
| I17 | /documentation/xcode/understanding-user-interface-responsiveness.md | resposta da interface |
| I18 | /documentation/xcode/understanding-hangs-in-your-app.md | travamentos |
| I19 | /documentation/xcode/understanding-hitches-in-your-app.md | engasgos |
| I20 | /documentation/xcode/reducing-your-app-s-launch-time.md | abertura |
| I21 | /documentation/xcode/reducing-your-app-s-memory-use.md | memória |
| I22 | /documentation/xcode/identifying-high-memory-use-with-jetsam-event-reports.md | *jetsam* |
| I23 | /documentation/xcode/addressing-watchdog-terminations.md | cão de guarda |
| I24 | /documentation/foundation/processinfo/thermalstate-swift.enum.md | estado térmico |
| I25 | /library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/RespondToThermalStateChanges.html | o que cortar em cada estado; arquivado, escrito para o Mac |
| I26 | /documentation/security/protecting-keys-with-the-secure-enclave.md | Secure Enclave |
| I27 | https://support.apple.com/guide/security/secb010e978a/web | proteção de arquivos |
| I28 | /documentation/devicecheck/establishing-your-app-s-integrity.md | App Attest |
| I29 | /documentation/bundleresources/describing-use-of-required-reason-api.md | manifesto de privacidade |
| I30 | /app-store/review/guidelines/ | regras da revisão |
| I31 | /news/upcoming-requirements/ | prazos da loja |
| I32 | /support/xcode/ | versões do Xcode |
| I33 | /testflight/ | TestFlight |
| I34 | /support/compare-memberships/ | conta grátis e paga |
| I35 | /programs/whats-included/ | preço |
| I36 | /support/app-distribution-in-brazil/ | regras no Brasil |
| I37 | /forums/thread/813300 | cena obrigatória |
| I38 | /documentation/uikit/managing-your-app-s-life-cycle.md | ciclo de vida |
| I39 | https://www.swift.org/blog/swift-6.2-released/ | concorrência no Swift 6.2 |
| I40 | /documentation/usernotifications/sending-notification-requests-to-apns.md | APNs |
| I41 | https://www.ecorpit.com/ios-27-liquid-glass-xcode-27-migration-guide-2026/ | visual novo; **terceiro** |
| I42 | https://www.forasoft.com/blog/article/how-to-implement-screen-sharing-in-ios-1193 | extensão com 50 MB; **terceiro** |
| I43 | https://www.macobserver.com/news/app-store-ios-13-minimum-target/ | prazo de abril de 2027; **terceiro** |
| I44 | /documentation/xcode/understanding-and-improving-swiftui-performance.md | desempenho do SwiftUI |
| I45 | /help/app-store-connect/test-a-beta-version/testflight-overview | 90 dias por versão |

## Estudos e fontes comuns

| | Fonte | Situação |
|---|---|---|
| C1 | Huang et al. *A Close Examination of Performance and Power Characteristics of 4G LTE Networks*, MobiSys 2012 | resumo lido |
| C2 | Huang et al. *Screen-Off Traffic Characterization and Optimization in 3G/4G Networks*, IMC 2012. https://web.eecs.umich.edu/~zmao/Papers/imc12.pdf | lido |
| C3 | Ilovan, 2026: um app em cinco tecnologias. https://arxiv.org/abs/2609.21544 | lido; um app, um autor |
| C4 | *Analyzing the Resource Usage Overhead of Mobile App Development Frameworks*, EASE 2023 | resumo lido |
| C5 | Níveis de suporte do Rust. https://doc.rust-lang.org/rustc/platform-support.html | lido |
| C6 | UniFFI para Swift. https://mozilla.github.io/uniffi-rs/latest/swift/overview.html | lido |
| C7 | Kotlin Multiplatform. https://kotlinlang.org/docs/multiplatform/supported-platforms.html | lido |
| C8 | StatCounter, Brasil. https://gs.statcounter.com/os-market-share/mobile/brazil | lido, novembro de 2026; mede acessos à web |
| C9 | ANPD, ECA Digital. https://www.gov.br/anpd | lido |
| C10 | Runners do GitHub. https://docs.github.com/en/actions/reference/runners/github-hosted-runners | lido |
| C11 | InfoQ, reescrita do Discord. https://www.infoq.com/news/2026/11/discord-rust-rewrite-gpui-zed | lido; números da própria empresa |
| C12 | Element X. https://element.io/blog/element-x-ignition/ | lido; o "6000 vezes mais rápido" vem **sem método** |
| C13 | Bhat, Gumussoy e Ogras. *Power and Thermal Analysis of Commercial Mobile Platforms*, DATE 2019. https://arxiv.org/abs/1904.09814 | resumo lido; Nexus 6P e uma placa de testes |
| C14 | OWASP MAS: MASVS, MASWE e MASTG. https://mas.owasp.org | apresentação lida |

## Livros e materiais (referência)

- *Programming Android with Kotlin*, Laurence e outros: corrotinas a fundo.
- *Jetpack Compose Internals*, Jorge Castillo.
- *Android Internals*, Jonathan Levin; e o código, em https://cs.android.com.
- *\*OS Internals*, Jonathan Levin, três volumes: XNU, espaço do usuário e segurança.
- *Thinking in SwiftUI* e *Advanced Swift*, objc.io.
- *iOS and macOS Performance Tuning*, Marcel Weiher.
- *Release It!*, Michael Nygard: o servidor e o app sobrevivendo ao mundo real.
- https://perfetto.dev/docs, para aprender a ler um rastro.
- https://dontkillmyapp.com, sobre fabricantes.

## Apps abertos para estudar

Leia para entender. Os dois primeiros têm licença que obriga a abrir o código derivado: **não copie** para cá sem conferir.

- **Element X** (Android e iOS): núcleo em Rust com UniFFI, telas nativas. https://github.com/element-hq
- **Signal** (Android e iOS): push, chamada e segundo plano levados ao limite. https://github.com/signalapp
- **Now in Android**, do Google (licença Apache 2.0, a exceção): arquitetura e testes de referência. https://github.com/android/nowinandroid
