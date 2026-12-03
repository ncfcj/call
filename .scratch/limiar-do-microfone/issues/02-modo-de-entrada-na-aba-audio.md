# Modo de entrada na aba Áudio, com a barra e o medidor na chamada

Status: ready-for-human
Prioridade: alta (3)
Depende de: 01

## O que fazer

- Na aba Áudio, o "Modo de entrada": Detecção de voz (com "Ajustar automaticamente" e a barra de
  sensibilidade de -100 a 0 dB) ou Apertar para falar.
- O medidor ao vivo atrás da barra, dentro de uma chamada, com a parte acima do limiar em verde.
- A tecla de PTT sai do campo solto e vira o segundo modo; quem tinha tecla abre nele.
- Instalação nova começa com o automático ligado; quem já usa continua como hoje.
- O modal de novidades avisa da opção.

## Como conferir

- `scripts/teste-desktop-limiar.ps1`, com duas contas (ver o plano de testes da spec).

## Comments
- Entrou no PR da issue 01, a pedido do usuário: "Modo de entrada" com Sempre aberto, Detecção
  de voz (o automático, a barra de -100 a 0 dB e o medidor verde acima do limiar) e Apertar
  para falar. O "Sempre aberto" virou um modo próprio (`InputKind::Open`), e a barra e o
  automático ficam guardados quando se troca de modo.
- A tecla de PTT saiu do campo solto; o botão "Desligar" saiu (é só trocar de modo), e a tecla
  continua guardada para quando o Push-to-Talk voltar. Sem tecla escolhida, nesse modo o
  microfone fica fechado.
- Mexer na barra desliga o automático. O automático roda a cada 100 ms quando há nível para
  ler: na chamada ou no teste do microfone. O limiar que ele acha só é salvo junto com a
  próxima mudança nas configurações.
- O aviso no modal de novidades é a seção 0.10.0 do CHANGELOG.
