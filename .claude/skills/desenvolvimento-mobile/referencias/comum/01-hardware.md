# O aparelho por dentro

O que há num celular, como um app chega até cada peça e o que isso custa. Vale para os dois sistemas; as APIs ficam em
[android/03-hardware.md](../android/03-hardware.md) e [ios/03-hardware.md](../ios/03-hardware.md). CPU, cache, memória e GPU em geral estão na skill
`fundamentos-de-computacao`.

## O caminho entre o app e o hardware

```
        Android                                   iOS
 app (Kotlin, Rust, C++)                   app (Swift, Rust, C++)
   │ framework (API Java) ou NDK             │ frameworks (UIKit, AVFoundation, Metal...)
   │ Binder: troca de processo               │ XPC / Mach: troca de processo
 serviço do sistema (câmera, áudio, sensor)  daemon do sistema (câmera, áudio, Bluetooth)
   │ HAL: interface que o fabricante cumpre  │ (Apple escreve os dois lados)
 kernel Linux + driver                      kernel XNU + driver
   │                                         │
 hardware de dezenas de fabricantes         hardware de um fabricante
```

O app **quase nunca fala com o hardware**. Ele pede a um processo do sistema, que confere a permissão, arbitra a disputa com outros apps e fala com o driver. Três
consequências que explicam muita decisão:

1. **O sistema pode tirar o recurso de você** a qualquer momento: ligação que chega, outro app que abre a câmera, tela que bloqueia, calor. Todo código de câmera, áudio
   e localização precisa tratar "perdi" e "voltou". Isso é caminho normal, não erro raro.
2. **Cada chamada atravessa processos.** Barata para comandos, cara para dados em massa. Por isso vídeo e áudio usam memória compartilhada: o app recebe a referência
   de um buffer (`Surface`/`HardwareBuffer` no Android, `CVPixelBuffer`/`IOSurface` no iOS), não uma cópia. Trazer um quadro para a memória comum joga fora essa
   vantagem. [prática]
3. **No Android, a mesma API tem muitos comportamentos.** A HAL é um contrato que cada fabricante implementa. [doc: A1] Então: pergunte a capacidade em tempo de execução, tenha
   um plano B e teste em mais de uma marca. No iOS a variação é por geração do aparelho.

## O chip (SoC)

Um chip só reúne CPU, GPU, modem, processador de imagem da câmera (ISP), codificadores de vídeo, processador neural (NPU), DSP de áudio e área segura. A memória RAM é
**uma só e compartilhada**: não existe "memória de vídeo" separada.

| Peça | Para que serve | Regra prática |
|---|---|---|
| Núcleos grandes e pequenos | os grandes para resposta rápida, os pequenos para trabalho longo e barato | não fixe núcleo; diga ao sistema a urgência (prioridade de thread, QoS) e deixe-o escolher |
| GPU | interface, jogos, efeitos | desenha por blocos (*tile-based*): sobrepor camadas e ler de volta o que foi desenhado custa caro |
| Codec de vídeo | H.264, HEVC e, em chips novos, AV1 | **sempre** por hardware para vídeo longo; por software esquenta e gasta |
| ISP | transforma o sinal do sensor em foto e vídeo | peça a ele o tamanho certo em vez de redimensionar depois |
| NPU | modelos de IA no aparelho | use a camada do sistema (Core ML, LiteRT), nunca um chip específico |
| DSP / sensor hub | recebe sensores e áudio com a CPU dormindo | é o que torna viável contar passos o dia inteiro |
| Área segura | guarda chaves, confere biometria | a chave não sai de lá; o app só pede operações |

## Energia: a conta que manda em tudo

Uma bateria de 5.000 mAh a 3,85 V guarda **~19 Wh**. [conta] Dividindo pela potência média, sai a duração:

| Potência média do aparelho | Duração | O que costuma ser [prática, meça no seu] |
|---|---|---|
| 0,05 W | ~16 dias | parado, tela apagada, modem dormindo |
| 0,8 W | ~24 h | voz com a tela apagada |
| 2 W | ~9,5 h | tela acesa, uso leve |
| 5 W | ~3,8 h | câmera, vídeo e rede móvel juntos |

Quem gasta: **tela, rádio celular, GPS, câmera, CPU em frequência alta**. O segredo não é fazer menos contas, é **deixar o aparelho dormir**: um trabalho de 50 ms a
cada segundo impede o sono profundo e custa muito mais que os mesmos 50 ms juntos. Agrupe, termine e durma. O rádio está em
[02-energia-e-rede.md](02-energia-e-rede.md).

## Calor: o limite de verdade

Celular não tem ventoinha. O chip alcança por segundos um desempenho que **não sustenta por minutos**: ao esquentar, o sistema baixa a frequência, reduz o brilho e pode
desligar a câmera. [doc: A32, I24] Regras:

- Meça depois de **15 a 30 minutos** de uso, não no primeiro. Um teste de 1 minuto aprova o que vai falhar. [prática]
- Escute o estado térmico e tenha **degraus prontos**: menos quadros por segundo, menor resolução, menos efeito. Descer cedo e um pouco é melhor que cair muito e tarde.
- Aparelho carregando, no sol ou com capa grossa começa mais perto do limite. Teste um desses casos.

## Memória

Não há arquivo de troca como no PC: o sistema comprime páginas e, quando falta, **mata processos**, começando pelos que não estão à vista. Daí duas regras:

- **Estado que importa vai para o disco na hora**, não "ao fechar". O app pode sumir sem aviso.
- **Gastar menos memória em segundo plano é continuar vivo.** Solte cache de imagem e buffers ao sair da tela.

Conta que surpreende: uma foto de 12 MP aberta em RGBA ocupa 12 × 4 = **48 MB**, qualquer que seja o tamanho do JPEG. Um quadro 4K em NV12 tem ~12,4 MB; três na fila são
37 MB. [conta] Decodifique a imagem no tamanho em que ela aparece.

## Tela e toque

- 60 Hz dão **16,7 ms** por quadro; 90 Hz, 11,1; 120 Hz, **8,3 ms**. [conta] O prazo é para tudo: seu código, o layout e o desenho.
- A taxa é **variável**: o sistema baixa para 10 Hz ou menos numa tela parada. Animação à toa impede isso e gasta bateria.
- Densidade muda, então medida é em `dp` (Android) ou `pt` (iOS), nunca em pixel.
- Dobrável, tablet e janela dividida mudam o tamanho **com o app aberto**. Trate tamanho como dado que muda, não como constante.

## Rádios e proximidade

| Rádio | Alcance típico | Bom para | Cuidado |
|---|---|---|---|
| Celular (4G/5G) | km | tudo, em qualquer lugar | caro em energia ao acordar; dados podem ser pagos; IP muda |
| Wi-Fi | dezenas de m | dados grandes | troca para celular sem avisar o socket |
| Bluetooth LE | ~10 a 50 m | sensor, relógio, acessório | vazão baixa; descobrir é caro, manter conectado é barato |
| Bluetooth clássico | ~10 m | áudio | com o microfone do fone aberto, a qualidade cai no perfil de chamada (HFP) |
| NFC | ~4 cm | pagamento, crachá, parear | leva o usuário a encostar |
| UWB | ~10 a 30 m | distância e direção com precisão de dezenas de cm | só em parte dos aparelhos |
| GNSS (GPS) | mundo | posição ao ar livre | primeiro ponto demora; gasta bastante |

Os alcances são ordens de grandeza [prática]: parede, corpo e antena mudam tudo.

## Permissões: a mesma ideia nos dois

1. **Não peça se der para não pedir.** Seletor de foto, de contato e de arquivo entregam só o que a pessoa escolheu, sem permissão.
2. **Peça na hora do uso**, depois de um toque que explica por quê. Pedido na abertura do app é recusado e, no iOS, o sistema só pergunta uma vez.
3. **Trate o "não" como caminho normal**: diga o que deixa de funcionar e leve às configurações. Não bloqueie o resto.
4. **Permissão muda com o app aberto** ou entre um uso e outro. Confira antes de cada uso, não só na primeira vez.
5. Microfone e câmera acendem um indicador do sistema. Se acendeu quando a pessoa não espera, você perdeu a confiança dela.

## Lista de conferência para um recurso de hardware

- [ ] Existe em todos os aparelhos-alvo? O que aparece em quem não tem?
- [ ] Qual permissão, em que momento, e o que acontece com o "não"?
- [ ] O que acontece quando o sistema toma o recurso no meio? E quando devolve?
- [ ] Funciona com a tela apagada? O sistema **permite**? (capítulos 02 de cada sistema)
- [ ] Quem libera o recurso, em todos os caminhos de saída, inclusive no erro?
- [ ] Quanto gasta em 30 minutos e quanto esquenta?
- [ ] Os dados passam por referência, ou estou copiando?
