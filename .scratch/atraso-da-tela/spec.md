# Tela em tempo real: tirar o atraso de quem assiste

Status: needs-info
Prioridade: alta (42; pedido do Nilton em 21/12/2026)
Depende de: nada
Bloqueia: `acesso-a-tela-compartilhada` (o controle remoto só presta com a imagem em tempo real)

Quem assiste vê a tela mais de 1 segundo depois. O objetivo é chegar o mais perto possível do tempo
real, e ficar lá mesmo quando a rede piora. O que está como **[palpite]** ainda não foi medido.

## O que já sabemos

### A transmissão com atraso rodou na versão antiga

O `log.txt` do PC do Nilton mostra a transmissão de 21/12, das 21:05 às 22:42: 4K 60 fps nos
primeiros 6 minutos, depois 1080p 60 fps. Era a **v0.26.1**, que codifica pela CPU. A v0.27.0, com o
codificador da placa de vídeo, saiu às 21:14 do mesmo dia, com a transmissão no ar. O log não anota o
atraso, então ele não diz onde foi parar aquele 1 segundo. Repetir o teste com os dois lados na
v0.27.1 faz parte da primeira issue.

### Com rede boa, o Nexus não atrasa; com banda apertada, passa de 1 segundo

Medição de 21/12 na nuvem, com o servidor e o cliente de verdade (`6f731d3`), quadros sintéticos a
60 fps e uma rede simulada entre cada pessoa e o servidor. O tempo vai da entrega do quadro ao cliente
do host até ele chegar inteiro em quem assiste. Não inclui captura, codificação, decodificação nem
desenho. Cada linha durou de 15 a 18 s.

| Vídeo | Rede em cada trecho | Mediana | p95 | Pior |
| --- | --- | --- | --- | --- |
| 4K60 (24,9 Mbps) | perfeita | 1,5 ms | 2,4 ms | 12 ms |
| 4K60 | 5 ms de ida, sem perda | 14 ms | 15 ms | 18 ms |
| 4K60 | 5 ms de ida, 0,5% de perda | 35 ms | 74 ms | 115 ms |
| 4K60 | 5 ms de ida, 2% de perda | 67 ms | 104 ms | 158 ms |
| 4K60 | 15 ms de ida, 0,5% de perda | 83 ms | 144 ms | 217 ms |
| 1080p60 (6,2 Mbps) | 15 ms de ida, 0,5% de perda | 34 ms | 94 ms | 167 ms |
| **4K60** | **banda de 25 Mbps** | **1.319 ms** | **1.658 ms** | **2.213 ms** |
| **1440p60 (11 Mbps)** | **banda de 10 Mbps** | **2.562 ms** | **3.252 ms** | **3.273 ms** |
| 1080p60 | banda de 10 Mbps | 34 ms | 35 ms | 38 ms |

Nas linhas de banda, a ida é de 5 ms e o roteador simulado guarda até 1 MB na fila. Nas duas em
negrito, centenas de quadros também se perderam (358 e 377).

**A causa mais provável do atraso é essa fila.** O app manda uma taxa fixa, calculada só pelo tamanho
e pelo fps (`screen.rs`, `bitrate`), e ninguém confere se ela cabe na internet. Quando não cabe, o
excesso espera no roteador, e tudo passa a chegar atrasado. O Nexus já sabe estimar a banda
(`EstimativaDeBanda`), mas nada liga nem usa essa estimativa. Falta confirmar numa chamada real.

A conta do servidor de casa: cada pessoa que assiste em 4K60 gasta 25 Mbps de subida da casa do
Nilton. Com três, são 75 Mbps.

### Onde mais há tempo a ganhar

Achado lendo o código da v0.27.1:

| Onde | O que acontece | Custo |
| --- | --- | --- |
| Captura (`screen.rs`) | Pergunta por quadro novo a cada 16,7 ms, em vez de ser avisada | 0 a 17 ms |
| Host, da captura ao codificador | O quadro desce da GPU para a memória, muda de formato duas vezes e sobe para a GPU | alguns ms em 4K **[palpite]** |
| Codificador (`hardware.rs`) | ~7 ms por quadro em 4K60, medido na Etapa 0. Se atrasar mais de 30 ms uma vez, passa a entregar sempre o quadro anterior, e nada o traz de volta | 7 ms; +17 ms depois de um tropeço |
| Envio (`nexus-cliente`, `nexus-sfu`) | Os pacotes de um quadro saem numa rajada; o que não cabe no buffer do sistema é jogado fora e precisa ser reenviado | uma ida e volta por perda |
| Servidor (`motor.rs`) | Espera o quadro inteiro antes de repassar | o tempo de o quadro chegar |
| Perda de pacote (`str0m`) | Os quadros seguintes ficam presos até 5 tentativas de reenvio, em cada trecho | na pior hipótese, ~0,7 s por trecho enquanto a biblioteca não mediu a ida e volta |
| Quem assiste (`nexus_screen.rs`) | Decodifica pela CPU: 14 ms por quadro em 4K e 3,6 ms em 1080p, medidos na nuvem. Num PC mais fraco não acompanha 4K60, e a imagem trava até o próximo quadro-chave | 4 a 20 ms, ou travadas |
| Desenho (`iced`) | Espera a atualização do monitor | 0 a 17 ms a 60 Hz |

## Metas

Do quadro aparecer na tela do host até ser entregue ao monitor de quem assiste, em 1080p60 e 4K60, com
placa de vídeo dos dois lados:

| Situação | Mediana | p95 |
| --- | --- | --- |
| Mesma rede, por cabo | até 30 ms | até 50 ms |
| Pela internet, com 30 ms de ida e volta somando os dois trechos | até 50 ms | até 90 ms |
| Banda menor que a taxa, ou 2% de perda | até 100 ms | até 200 ms |

- **O atraso nunca acumula:** se passar de 200 ms, volta à meta em até 1 s.
- Na internet, a distância é um piso que nenhum código tira.
- A meta de 10 ms de 16/12 vale para o que é nosso processamento, sem o codificador nem a espera dos
  monitores. Só o codificador já leva ~7 ms, e um monitor de 60 Hz atualiza a cada 17 ms.

Para comparar: o Parsec diz levar [menos de 10 ms](https://parsec.app/blog/description-of-parsec-technology-b2738dcc3842)
para codificar e decodificar, com o quadro sempre na GPU. Um projeto parecido com o nosso mediu
[53 ms de mediana e 71 ms no p95](https://dev.to/yukiohira0416/under-60ms-end-to-end-realtime-remote-desktop-on-windows-nvenccudafec-de7)
de ponta a ponta em rede local com cabo. A nossa meta de rede local é mais apertada e pode precisar de
ajuste depois da primeira medição.

## A regra que guia tudo

**Quadro velho não vale nada.** Entre mostrar tudo com atraso e pular quadros para ficar no presente, o
app pula. Vale do host ao monitor de quem assiste: nenhuma fila guarda mais que o quadro atual e o
seguinte.

## O trabalho, na ordem

Cada item é uma issue e um PR que funciona sozinho. A ordem ataca primeiro o que custa segundos, depois
o que custa milissegundos.

### 1. Medir o atraso de verdade

- Cada quadro leva a hora da **captura**. Hoje o horário é marcado depois de codificar, o que esconde
  essa parte.
- Os relógios dos dois PCs se acertam por um vai e vem curto de mensagens pelo servidor.
- O `log.txt` ganha, a cada 30 s, a mediana e o p95 de cada etapa: captura, codificação, rede, espera
  por reenvio, decodificação e desenho.
- Quem assiste vê o atraso na barra da tela, ao lado da qualidade (ex.: "42 ms").
- O laboratório de rede ruim desta spec entra no repositório do Nexus e passa a rodar no CI, com
  limites que barram regressão.
- Repetir a transmissão que deu mais de 1 s, com os dois lados na v0.27.1.

### 2. Nunca mandar mais do que a rede aguenta

- Ligar a estimativa de banda nos dois trechos: host até o servidor, e servidor até cada pessoa.
- A taxa do codificador segue a banda que existe, ao vivo. **Resolução e fps ficam os do host**, como
  decidido em 12/12: com menos banda, a imagem perde nitidez no movimento, sem atrasar.
- Reduz quando a fila cresce ou há perda; sobe aos poucos quando sobra. Uma queda na estimativa,
  sozinha, não reduz nada: foi o erro do LiveKit, corrigido no PR 116.
- Os pacotes de um quadro saem espalhados em poucos milissegundos, em vez de numa rajada.
- O servidor joga fora quadros vencidos de quem não acompanha e retoma num quadro que dê para
  decodificar.
- O que fazer quando só uma pessoa tem internet lenta está em "Em aberto".

Técnica conhecida: [controlar pelo crescimento da fila](https://cs538.github.io/readings/carlucci16.pdf)
manteve a espera mediana em 20 ms num teste com banda variável, usando 84% dela.

### 3. Perder um pacote sem parar a imagem

- Buffers maiores no UDP do servidor e do app, e envio que espera uma vaga em vez de descartar.
- Prazo curto para o reenvio: o pacote que não chega a tempo é abandonado, e a imagem segue de um ponto
  novo.
- Recuperar sem um quadro-chave enorme, quando o codificador aceitar: referência a um quadro que a
  pessoa já tem, ou renovação da imagem por partes.
- Medir se vale mandar pacotes de correção (FEC). Eles evitam a ida e volta do reenvio, mas gastam
  banda. [Um estudo de jogos na nuvem](https://www.usenix.org/system/files/nsdi25-an.pdf) usa FEC como
  defesa principal, porque só o reenvio não cumpre 100 ms.

### 4. Host: da tela à rede sem sair da GPU

- A captura avisa quando há quadro novo, em vez de o app perguntar.
- A imagem vai da captura ao codificador dentro da placa de vídeo, sem descer para a memória.
- O codificador que ficou um quadro para trás alcança o presente.
- Medir o codificador da NVIDIA pelo Media Foundation a 60 fps: há [relato de 2018](https://forums.developer.nvidia.com/t/nvenc-h-264-encoder-mft-latency-increases-when-framerate-is-limited/63930)
  de ele subir de 3 para 12 ms nesse ritmo. Se acontecer aqui, usar a biblioteca da própria NVIDIA.

### 5. Quem assiste: decodificar e desenhar na GPU

- Decodificador da placa de vídeo, com o OpenH264 de reserva.
- A imagem decodificada vai direto para o desenho, sem passar pela memória.
- Testar o desenho sem esperar o monitor (`mailbox`), que o iced já aceita, conferindo se a imagem não
  rasga.

### 6. Encurtar o caminho, se a medição pedir

- O servidor repassa pacote a pacote, sem montar o quadro.
- Conexão direta entre duas pessoas (`chamada-p2p`), útil quando as duas estão longe do servidor.

Depois da 3, o controle remoto já pode ser testado a sério; a 4 e a 5 dão a sensação de mouse local. O
protocolo e a permissão do controle podem andar em paralelo.

## Onde mexe

| Lugar | Issues |
| --- | --- |
| `nexus-transporte` | 1, 2, 3 (cada mudança com teste no contrato) |
| `nexus-sfu` | 1, 2, 3, 6 |
| `nexus-cliente`, `nexus-proto` | 1, 2, 3 |
| `nexus-video` | 3, 4, 5 |
| `call-desktop` | 1, 2, 4, 5 |

Versões antigas do app continuam funcionando na mesma sala, sem as melhorias. Quando uma issue mexe no
servidor, o deploy do Nexus vem antes da release do app. O banco e a API do Call não mudam.

## Plano de testes

Automatizados, na rede simulada:

- Banda menor que a taxa: o atraso volta para menos de 200 ms em até 1 s, e a imagem continua.
- Banda que cai de 50 para 8 Mbps no meio e depois volta: a taxa desce e sobe junto.
- Perda de 0,5%, 2% e 5%, com e sem reordenação: dentro das metas, sem imagem parada.
- Três pessoas assistindo, uma com internet ruim: as outras duas não sentem.
- Estimativa que cai sem perda nem fila: a taxa não muda (o caso do PR 116).
- Codificador que trava por 100 ms uma vez: o atraso não fica maior depois.
- App antigo e novo na mesma sala.

No Windows, com o PC do Nilton e outro computador, por 10 minutos em 1080p60 e em 4K60:

- Um cronômetro na tela do host e uma foto pegando os dois monitores, para conferir o número do app.
- Um download pesado no meio da transmissão.
- Alguém assistindo de fora da casa.

Regressão: memória estável em 1 h, CPU do host igual ou menor, voz sem cortes com a tela no ar.

**Aceite:** as metas da tabela, no log dos dois lados, e uma noite de uso sem ninguém notar atraso.

## Em aberto, com o Nilton

**Quando a internet de uma pessoa não aguenta a tela, o que muda?**

- **Só ela perde fluidez (recomendado).** O vídeo sai em duas camadas de tempo, e o servidor manda
  metade dos quadros a quem não acompanha. Os outros continuam com tudo. Se nem a metade couber, a tela
  dela pula quadros até a rede melhorar. Depende de o codificador de cada placa aceitar as camadas
  **[palpite]**.
- **A qualidade baixa para todos.** O host segue a pessoa mais lenta. Mais simples, e uma internet ruim
  estraga a imagem do grupo.

Nos dois casos, o host reduz a taxa quando o problema é a internet dele.

## Fora desta spec

H.265 e AV1, 120 fps, HDR, escolha de resolução por quem assiste e o atraso da voz.
