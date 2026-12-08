# Menos CPU para assistir a uma tela

Status: ready-for-human
Prioridade: média
Depende de: 02

## O problema

Medição de 08/12/2026 (microbenchmarks no Linux, com o iced 0.14 isolado): o que pesa na tela
compartilhada é o vídeo, não a interface. Um ciclo de view, layout e desenho custa menos de 1 ms
até com 1000 mensagens no canal, mas converter um quadro 4K de I420 para RGBA custa uns 4 ms
(24% de um núcleo a 60 fps), em 33 MB novos por quadro.

Quem assistia convertia todo quadro até 4K (`screen::MAX`), mesmo com a tela num bloco pequeno,
e a "Automática" pedia sempre a camada maior: decodificar 4K para mostrar 800 px. E cada quadro
passava duas vezes pelo `update` (o `ScreenFrame` e o `FrameReady`), com duas views e dois
redesenhos da janela inteira.

## O que fazer

- Um `sensor` no bloco da tela assistida mede o tamanho dele (em pixels da tela, pela escala da
  janela). Os quadros são reduzidos até esse tamanho antes de virar RGBA (`screen::Limit`).
- A "Automática" pede ao servidor a menor camada que enche o bloco (`screen::auto_layer`), de novo
  quando o bloco muda (tela cheia, janela redimensionada) ou a sala muda. A escolha do menu continua
  valendo como antes. O botão da resolução mostra o tamanho que chega, não o reduzido.
- Os quadros descem numa `Task` (converte, aloca na GPU e só então vira mensagem), no lugar da
  `Subscription`: um ciclo do iced por quadro, não dois. A prévia da sua tela vai pelo mesmo
  caminho.
- A qualidade padrão de transmitir continua a máxima que a tela do host permite (decisão do dono).

Fica para depois: o `sync_texts` O(n²), a virtualização da lista de mensagens e os ícones SVG
(medidos, todos abaixo de 0,3 ms).

## Teste

`scripts\teste-desktop-cpu-tela.ps1`: duas janelas, a Ana transmite em 4K 60fps e a Bia assiste.
No bloco, a Bia recebe uma camada menor, e o log diz qual; na tela cheia, a maior. O script mede a
CPU nos dois casos com o `scripts\medir.ps1`, para comparar com a versão anterior.
