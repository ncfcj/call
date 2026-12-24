# Com que tecnologia fazer

## A pergunta certa

Não é "qual é a mais rápida?", e sim **onde está a parte difícil do seu app?**

- Difícil é **tela e formulário**, igual nos dois sistemas: multiplataforma economiza de verdade.
- Difícil é a **integração com o sistema** (chamada, áudio, câmera, Bluetooth, segundo plano, widget): essa parte será nativa de qualquer jeito, e o que muda é
  quantas camadas ficam no meio.
- Difícil é **regra, protocolo ou mídia**: compartilhe o **núcleo** e deixe a tela nativa.

## Opções

| | Tela | O que se compartilha | A favor | Contra |
|---|---|---|---|---|
| **Nativo puro** | Compose e SwiftUI | nada | acesso total e no dia do lançamento; melhor depuração | tudo em dobro |
| **Núcleo em Rust + telas nativas** | Compose e SwiftUI | regra, protocolo, mídia | mesmo código no desktop e no servidor; desempenho previsível | ponte para manter; duas telas; equipe com três linguagens |
| **Kotlin Multiplatform** | nativas, ou Compose também no iOS | regra, e tela se quiser | natural para quem vem do Android; estável no Android e no iOS [doc: C7] | depurar do lado do Swift é pior; depende da cadeia da JetBrains |
| **Flutter** | própria, desenhada pelo motor | tudo | uma tela só, visual igual, ótima ferramenta | não parece do sistema sem esforço; Dart; integração por canais |
| **React Native** | componentes nativos, em JS | tudo | gente de web produz rápido; atualiza JS sem loja | dois mundos para depurar; versões e bibliotecas dão trabalho |
| **Web instalada (PWA)** | navegador | tudo | sem loja, um código | segundo plano, chamada e hardware muito limitados, pior no iOS |

## O que os estudos dizem, e o que não dizem

- Um mesmo app em cinco versões, 16.000 execuções num iPhone 15 e num Pixel 6 Pro: nas operações fora da tela, o nativo foi o mais rápido. Kotlin Multiplatform ficou
  **6% a 11%** atrás; Flutter, 47% (iOS) e 242% (Android); React Native, 92% e 169%. O código encolheu de 40% a 54%. [estudo: C3] É **um** app, de **um** autor,
  sem medir CPU, memória, energia nem fluidez: serve de indício, não de sentença.
- Em dez testes de CPU, pelo menos um framework multiplataforma gastou menos energia que o nativo em Java em **cinco**; o React Native foi o mais pesado em todos eles,
  mas gastou menos num app de animação contínua. [estudo: C4] Conclusão dos autores: depende do que o app faz.
- Ninguém mostrou que o usuário **percebe** essas diferenças num app comum. A escolha costuma ser decidida por equipe, integração e manutenção.

## Quem já fez núcleo em Rust com tela nativa

| Quem | O quê | Lição |
|---|---|---|
| Signal | `libsignal`, criptografia em Rust, com pontes para Java e Swift | o que não pode divergir entre plataformas mora num lugar só |
| Element X (Matrix) | SDK em Rust, com UniFFI, e telas em Compose e SwiftUI | é o desenho mais próximo do app do Call; o código é aberto: https://github.com/element-hq/element-x-android [doc: C12] |
| Discord | por anos em React Native. Em novembro de 2026 mostrou a reescrita com **telas nativas e núcleo em Rust dividido com o desktop**; abertura abaixo de 2 s contra ~5 s do antigo [terceiro: C11] | é número da própria empresa, em demonstração, e mudou tudo junto. Mostra a direção, não prova a causa |

## Rust em celular: o que saber

- Os alvos `aarch64-linux-android` e `aarch64-apple-ios` são **nível 2**: o projeto Rust garante que compilam, mas não que os testes passam. [doc: C5] Teste você.
- **UniFFI** gera Kotlin e Swift a partir do Rust. No Swift 6 o suporte é parcial: o código assíncrono gerado ainda não é `Sendable`; e um pânico numa função que não devolve
  erro derruba o app. [doc: C6]
- Android: `cargo-ndk`, um `.so` por ABI, alinhado a 16 KB (padrão no NDK 28 ou mais novo). [doc: A24]
- iOS: biblioteca estática por alvo (aparelho e simulador), juntas num `XCFramework`, importado como pacote Swift. Precisa das ferramentas da Apple, portanto de macOS.
- Guarde os símbolos de cada release: sem eles o relatório de queda não diz nada.

## Como decidir

1. Liste as cinco funções que fazem o app valer a pena. Quantas dependem de API do sistema? **Três ou mais: tela nativa.**
2. Já existe núcleo testado em outra linguagem? Reusar ganha de reescrever.
3. Quem vai manter isso daqui a dois anos, e em que linguagem essa pessoa pensa?
4. Vai ter iOS mesmo, com data? "Talvez um dia" não justifica multiplataforma hoje. Justifica só manter a regra fora da tela.
5. Na dúvida, faça **a função mais arriscada** num protótipo de poucos dias em cada candidata, no aparelho mais fraco, e meça.

Trocar de tecnologia depois custa um app novo. Trocar de biblioteca custa dias. Gaste o cuidado na primeira.
