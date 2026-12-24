# Decisões prontas

Cada linha traz a escolha padrão e o que a faz mudar. O porquê está no capítulo indicado. Padrão não é lei: é o que se escolhe **quando faltam razões para outra coisa**.

## Projeto

| Decisão | Padrão | Muda se | Onde |
|---|---|---|---|
| Tecnologia | núcleo compartilhado onde está a parte difícil, tela nativa | o app é formulário e tela igual nos dois: multiplataforma | [comum/06](comum/06-tecnologia.md) |
| Qual sistema primeiro | o que o **seu** grupo usa | público pagante ou parceiro exige o outro | [ios/01](ios/01-sistema.md) |
| Android mínimo | API 29 (Android 10) | precisa de API mais nova para a função central; ou há usuário em aparelho mais velho | [android/01](android/01-sistema.md) |
| iOS mínimo | as três últimas versões | função central exige a mais nova | [ios/01](ios/01-sistema.md) |
| Subir o alvo ou o SDK | uma vez por ano, como tarefa própria com teste | prazo da loja | os dois 01 |
| Biblioteca nova | só se poupa semanas, tem manutenção e cabe na privacidade declarada | | [comum/05](comum/05-seguranca-e-privacidade.md) |

## Execução

| Decisão | Padrão | Muda se | Onde |
|---|---|---|---|
| Conexão aberta no fundo | **não**: fecha e usa push | há chamada em curso | os dois 02 |
| Trabalho adiável | WorkManager / `BGTaskScheduler` | a pessoa está esperando | os dois 02 |
| Chamada chegando | Core-Telecom / LiveCommunicationKit | nenhuma razão comum para fugir do sistema | os dois 04 |
| Push | FCM v1 / APNs com chave `.p8` | aparelho sem Google: UnifiedPush ou conexão em serviço, com o custo dito | os dois 04 |
| Sincronizar | pedir o que mudou desde um número | dado pequeno: buscar tudo | [comum/02](comum/02-energia-e-rede.md) |

## Hardware

| Decisão | Padrão | Muda se | Onde |
|---|---|---|---|
| Foto | seletor ou câmera do sistema | a câmera **é** o produto | os dois 03 |
| Câmera no app Android | CameraX | controle manual fino: Camera2 | [android/03](android/03-hardware.md) |
| Som em tempo real | AAudio ou Oboe / Voice-Processing I/O | só tocar arquivo: Media3 / AVPlayer | os dois 03 |
| Cancelar eco | o do sistema, medido; um só | o do sistema falha nos aparelhos do seu público | os dois 03 |
| Mostrar vídeo | superfície própria | efeito sobre o quadro: GPU | os dois 03 |
| Codec ao vivo | H.264 em hardware | os dois lados confirmam outro **em hardware** | os dois 03 |
| Tela no iPhone | ScreenCaptureKit, a partir do 27 | precisa atender até o 26: extensão de 50 MB | [ios/03](ios/03-hardware.md) |

## Interface e entrega

| Decisão | Padrão | Muda se | Onde |
|---|---|---|---|
| Interface | Compose / SwiftUI | peça que ainda é melhor em View ou UIKit: misture | os dois 05 |
| Injeção | à mão | montagem passou de uma tela de código | [android/05](android/05-interface-e-codigo.md) |
| Segredo | Keystore / Chaves, só neste aparelho | | os dois 07 |
| Distribuir para amigos, Android | APK assinado, com **desenvolvedor verificado** | o grupo cresce: Play | [android/07](android/07-seguranca-e-loja.md) |
| Distribuir para amigos, iOS | TestFlight | app público: App Store | [ios/07](ios/07-seguranca-e-loja.md) |
| Liberar versão | aos poucos, com chave de desligar no servidor | correção de segurança: todos já | [comum/07](comum/07-testes-e-entrega.md) |

## Antes de aprovar uma função nova

1. Que recurso do sistema ela usa, em cada um? Existe nos dois? Desde qual versão?
2. Que permissão pede, em que momento, e como fica **sem ela**?
3. O que acontece com o app no fundo, com a tela bloqueada, e depois de o sistema matar o processo?
4. E sem rede, trocando de rede, e com 300 ms de ida e volta?
5. Quanto gasta por minuto de bateria, dados e calor? Como vai medir?
6. No aparelho mais fraco que prometemos, cabe no prazo do quadro?
7. A loja aceita? Muda a declaração de privacidade?
8. Dá para desligar pelo servidor se der errado?
9. Que versão antiga do app ainda vai falar com o servidor, e por quanto tempo?
10. Já existe pronto no sistema? Então por que fazer?

## Estimar

Multiplique a desconfiança pelo hardware, não pela tela. Tela comum erra pouco. **Áudio, Bluetooth, câmera, segundo plano e chamada** erram muito, porque o comportamento só aparece no
aparelho. Faça primeiro um protótipo que responda à dúvida, em aparelho real, e só então estime. [prática]
