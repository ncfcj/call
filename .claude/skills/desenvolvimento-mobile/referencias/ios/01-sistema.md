# iOS: o sistema

Retrato de 24/12/2026: a versão atual é o **iOS 27**, com Xcode 27 e Swift 6.4. Os códigos I1, I2... estão na [bibliografia](../bibliografia.md).

## As camadas

| Camada | O que é | O que muda para você |
|---|---|---|
| XNU (Mach e BSD) | processos, memória, energia, drivers | cada app numa **caixa de areia**; não há como criar outro processo |
| Core OS | rede, segurança, Bluetooth | `Network.framework`, Security, CryptoKit |
| Core Services | dados, localização, tarefas de fundo | |
| Mídia | AVFoundation, Core Audio, VideoToolbox, Metal | o caminho até câmera, som e codec |
| Interface | UIKit e SwiftUI | SwiftUI convive com UIKit; peças antigas ainda só existem no UIKit |

Diferenças que decidem projeto, em relação ao Android:

- **Um fabricante só.** Menos variação e menos surpresa: capacidade se deduz com mais segurança, mas a versão do sistema ainda se verifica com `if #available`.
- **Sem serviço em primeiro plano genérico.** O app roda no fundo só pelos **modos declarados** (02).
- **Sem carregar código baixado** que mude o que o app faz. [doc: I30]
- **Sem JIT** para apps comuns: interpretador roda, compilar em uso não.
- Tudo é **assinado**: app, extensões e bibliotecas, com permissões especiais (*entitlements*) presas ao perfil. Algumas a Apple libera só mediante pedido.

## Partes de um app

| Parte | Processo | Limite que morde |
|---|---|---|
| App | o principal | suspenso segundos depois de sair da tela |
| Extensão de aviso (*Notification Service*) | próprio | segundos, e pouca memória |
| Extensão de transmissão de tela (ReplayKit) | próprio | **50 MB** [terceiro: I42] |
| Widget, Live Activity | desenhado pelo sistema | sem código rodando continuamente |
| App Intents | app ou extensão | Siri, Atalhos, botão de ação |

App e extensão só trocam dados por **App Group** (pasta comum) e Chaves compartilhadas. O mesmo núcleo em Rust pode ir nos dois, mas pesa na memória da extensão.

## Versões

| Campo | Significa |
|---|---|
| *Deployment target* | o iOS mais antigo em que instala |
| SDK (vem com o Xcode) | as APIs conhecidas, e **liga comportamentos novos** |

É como o `compileSdk` e o `targetSdk` juntos: **trocar de Xcode muda o comportamento do app**. Planeje como mudança, não como manutenção.

Exigências da App Store [doc: I31, terceiro: I43]:

- Desde 28/04/2026: enviar com Xcode 26 e SDK 26.
- Desde 09/09/2026: alvo mínimo iOS 13.
- Em abril de 2027: SDK 27 e alvo mínimo iOS 15.

## O que muda com o SDK 27

- **Ciclo de vida por cena (`UIScene`) é obrigatório**: app sem ele **não abre**. [doc: I37] App em SwiftUI puro já usa.
- A saída que adiava o visual novo (`UIDesignRequiresCompatibility`) deixa de valer. [terceiro: I41]
- Compartilhar a tela passa ao **ScreenCaptureKit**, sem extensão. [doc: I11, I12]
- Interrupção de áudio ganha avisos novos, e o antigo fica desaconselhado. [doc: I9]

## Quem tem o quê

No Brasil, em novembro de 2026: Android com **88,5%** dos celulares, iOS com **11,5%**. [terceiro: C8] É medida de acessos à web, não de aparelhos, e o seu público pode ser outro: num
grupo fechado, **pergunte**.

## Desenvolver sem Mac

Compilar, assinar e enviar exigem macOS com Xcode; o Xcode 27 pede o macOS Tahoe 26.6. [doc: I32]

| Caminho | Serve para | Não serve para |
|---|---|---|
| Runner macOS do GitHub, grátis em repositório público [doc: C10] | compilar, testar no simulador, enviar ao TestFlight | depurar, medir em aparelho |
| Mac alugado na nuvem | quase tudo | latência de áudio e toque |
| Mac próprio (o mini mais simples basta) | tudo | |

Dá para **começar** pelo CI, com o núcleo em Rust compilando para `aarch64-apple-ios`. Para terminar um app com voz e vídeo, é preciso Mac e iPhone de verdade. [prática]
