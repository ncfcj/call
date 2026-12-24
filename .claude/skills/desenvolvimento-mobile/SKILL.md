---
name: desenvolvimento-mobile
description: Consultar em qualquer dúvida, decisão ou código de app para Android ou iOS, seja hardware, câmera, áudio, segundo plano, bateria, push, chamada, permissões, desempenho, segurança, testes ou loja.
---

# Desenvolvimento mobile: Android e iOS

Base técnica para projetar, escrever e revisar apps de celular, no Call ou em outro projeto. Pesquisa de 23 e 24/12/2026, com Android 17 e iOS 27 como versões atuais. Este arquivo traz o
essencial; os capítulos em `referencias/` trazem o mecanismo, os números e as fontes, com **pastas separadas para cada sistema**.

Se a pasta `referencias/` não estiver ao lado deste arquivo, leia os capítulos em
`https://raw.githubusercontent.com/ncfcj/call/main/.claude/skills/desenvolvimento-mobile/referencias/<arquivo>`.

## Como usar

1. Diga qual sistema, qual versão mínima e em que aparelho. Muita resposta muda com isso.
2. Abra o capítulo **do sistema** e, se for assunto novo, o comum antes. O resumo daqui não basta para decidir.
3. Os capítulos `android/` e `ios/` têm **os mesmos sete temas com os mesmos números**: para comparar, abra o par.
4. Versão, prazo de loja, preço e limite do sistema mudam todo ano: confira na fonte antes de fechar.
5. Áudio, câmera, codec, Bluetooth, calor e segundo plano só se confirmam em **aparelho real**. Se não foi testado, diga.

| Assunto | Android | iOS |
|---|---|---|
| Camadas, versões, o que mudou no sistema atual | [01](referencias/android/01-sistema.md) | [01](referencias/ios/01-sistema.md) |
| Ciclo de vida, segundo plano, tarefas, serviços | [02](referencias/android/02-ciclo-e-segundo-plano.md) | [02](referencias/ios/02-ciclo-e-segundo-plano.md) |
| **Hardware**: câmera, áudio, codec, tela, sensores, Bluetooth, código nativo | [03](referencias/android/03-hardware.md) | [03](referencias/ios/03-hardware.md) |
| Chamada, push e rede | [04](referencias/android/04-chamada-push-e-rede.md) | [04](referencias/ios/04-chamada-push-e-rede.md) |
| Compose, SwiftUI, concorrência, comportamento da tela | [05](referencias/android/05-interface-e-codigo.md) | [05](referencias/ios/05-interface-e-codigo.md) |
| Fluidez, abertura, memória, calor, ferramentas | [06](referencias/android/06-desempenho.md) | [06](referencias/ios/06-desempenho.md) |
| Segurança, testes, loja e distribuição | [07](referencias/android/07-seguranca-e-loja.md) | [07](referencias/ios/07-seguranca-e-loja.md) |

| Vale para os dois | Capítulo |
|---|---|
| O aparelho por dentro: chip, energia, calor, memória, permissões | [comum/01-hardware.md](referencias/comum/01-hardware.md) |
| Rádio, bateria, rede que muda, funcionar sem rede, push | [comum/02-energia-e-rede.md](referencias/comum/02-energia-e-rede.md) |
| Arquitetura, onde mora cada estado, núcleo compartilhado | [comum/03-arquitetura-e-estado.md](referencias/comum/03-arquitetura-e-estado.md) |
| Prazos e método de desempenho | [comum/04-desempenho.md](referencias/comum/04-desempenho.md) |
| Modelo de ameaça, OWASP, privacidade e lei | [comum/05-seguranca-e-privacidade.md](referencias/comum/05-seguranca-e-privacidade.md) |
| Nativo, Rust, Kotlin Multiplatform, Flutter, React Native | [comum/06-tecnologia.md](referencias/comum/06-tecnologia.md) |
| Testar, liberar aos poucos, acompanhar | [comum/07-testes-e-entrega.md](referencias/comum/07-testes-e-entrega.md) |
| **Escolhas padrão** e as dez perguntas antes de uma função nova | [decisoes.md](referencias/decisoes.md) |
| **Do sintoma à causa**, com os comandos | [diagnostico.md](referencias/diagnostico.md) |
| O app do Call hoje, riscos de cada etapa, e o iPhone | [call.md](referencias/call.md) |
| Fontes, o que ler primeiro, apps para estudar | [bibliografia.md](referencias/bibliografia.md) |

**Outras skills:** cor, letra, espaçamento e acessibilidade visual na `visual-e-usabilidade`. Codec, qualidade e protocolos de mídia na `transmissao-multimidia`. NAT, DNS e TLS na `fundamentos-de-rede`.
Código Rust na `rust-performatico`. Teoria de CPU e memória na `fundamentos-de-computacao`. Técnica de teste na `testes-de-codigo`. Aqui fica o que é **do celular**.

**Legenda da origem:** **[doc]** fabricante ou projeto oficial · **[estudo]** medição publicada · **[terceiro]** blog ou empresa · **[livro]** · **[conta]** calculado aqui · **[nosso]** visto no Call ·
**[prática]** costume da área, sem fonte única: valide. Códigos como A9, I5 e C1 estão na bibliografia.

## As doze ideias que resolvem quase tudo

1. **O app não é dono do aparelho.** O sistema suspende, mata, nega e retira recursos a qualquer hora. Projete para voltar, não para resistir.
2. **Fora da tela, o padrão é parado.** Conexão aberta no fundo não se sustenta: feche de propósito, use push e sincronize ao voltar. A exceção é o que a pessoa percebe, como uma chamada.
3. **Chamada é assunto do sistema.** Core-Telecom no Android, LiveCommunicationKit ou CallKit no iOS. No iPhone, push de chamada que não vira chamada **encerra o app**. [doc: I5]
4. **Permissão é pedida na hora do uso, e "não" é resposta válida.** Toda função precisa de um caminho sem ela.
5. **Pergunte a capacidade antes de usar.** Codec, câmera, bloco de áudio e taxa da tela variam. Pedido ao hardware é pedido: leia o que veio.
6. **Todo recurso de hardware pode sumir no meio.** Fone retirado, ligação chegando, calor, outro app na câmera. Tratar a perda é metade do código.
7. **Não copie vídeo.** Do decodificador à tela por superfície, sem passar pela CPU nem pelo Compose ou `body`.
8. **O callback de áudio é sagrado.** Nada de alocar, travar, registrar ou esperar.
9. **A thread principal só desenha.** Em 120 Hz há 8,3 ms por quadro, e chamada bloqueante ao Rust conta contra ela.
10. **Rádio e calor são o orçamento.** Juntar envios poupa mais que diminuí-los, e pico que dura minutos vira limitação. Meça depois de quente.
11. **Cada dado tem um dono só.** Estado desce, evento sobe; a tela é descartável.
12. **Não existe voltar versão no aparelho dos outros.** Libere aos poucos, tenha chave de desligar no servidor, e aceite apps velhos falando com ele.

## Números de bolso

| O quê | Android | iOS |
|---|---|---|
| Prazo do quadro | 16,7 ms em 60 Hz; 8,3 ms em 120 Hz [conta] | igual |
| Travou, para o sistema | 5 s sem responder ao toque [doc: A30] | travamento a partir de 250 ms nas ferramentas [doc: I18] |
| Tempo extra ao sair da tela | trabalho agendado, com cotas [doc: A7] | ~30 s para o app todo [doc: I2] |
| Dados em serviço no fundo | 6 h a cada 24 h, alvo 35 [doc: A5] | não existe equivalente geral [doc: I1] |
| Informar a chamada | aviso em 5 s [doc: A12] | antes de devolver o push [doc: I8] |
| Bluetooth no fundo | por serviço ou aparelho associado [doc: A21] | ~10 s por evento [doc: I14] |
| Segundo plano da captura de tela | serviço `mediaProjection` [doc: A22] | extensão de 50 MB até o iOS 26 [terceiro: I42]; modo próprio no 27 [doc: I11] |
| Página de memória | 16 KB, exigida pela Play; sem ela, atualização barrada a partir de 01/02/2027 [doc: A24] | 16 KB [doc: I21] |
| Loja hoje | alvo 36 [doc: A36] | Xcode 26 com SDK 26 [doc: I31] |
| Testar com o grupo | APK, com desenvolvedor verificado a partir de 2027 [doc: A37] | TestFlight, 10 mil pessoas, 90 dias por versão [doc: I33, I45] |
| Custo da conta | 25 dólares, uma vez [prática] | 99 dólares por ano [doc: I35] |

## Como responder

- Comece pela recomendação, numa frase, **dizendo para qual sistema e versão**.
- Explique o mecanismo: o que o sistema faz, e por quê.
- Dê o limite ou o número, com a origem. Separe regra do sistema, medição e hipótese.
- Se a pergunta serve aos dois sistemas, diga onde eles diferem.
- Diga o que faria a recomendação mudar.
- Termine com o teste que confirma: aparelho, comando e resultado esperado.
