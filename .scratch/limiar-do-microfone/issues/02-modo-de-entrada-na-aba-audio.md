# Modo de entrada na aba Áudio, com a barra e o medidor na chamada

Status: needs-triage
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
