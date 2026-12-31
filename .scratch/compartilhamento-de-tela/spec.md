# Compartilhamento de tela

Status: ready-for-human (feito; falta conferir o som entre dois PCs)
Prioridade: baixa (18; nem urgente nem importante) — a 01 saiu; a 02 (som) foi feita em 26/12; sobra a 03
Depende de: nada (triado em 05/12: vem antes da `chamada-de-video`, que reusa o vídeo daqui)
Bloqueia: `acesso-a-tela-compartilhada`, `jogo-remoto`

## Objetivo

Numa chamada (de servidor ou privada), mostrar a tela inteira ou uma janela para os outros, com o
som do computador opcional.

## Escopo inicial

- Escolher entre os monitores e as janelas abertas, com miniaturas.
- Uma tela compartilhada por pessoa; quem assiste escolhe qual ver.
- Parar a qualquer momento, pelo app ou por um atalho.

## Pontos de atenção

- **Captura.** Windows Graphics Capture (Windows 10 1903 ou mais novo) para tela e janela, ou DXGI
  Desktop Duplication para a tela inteira. Verificar se o SDK do LiveKit já expõe captura de tela
  na versão em uso; se não, captura própria entregando quadros ao `NativeVideoSource`, com a faixa
  marcada como fonte de tela (`TrackSource::Screenshare`).
- **Som do computador.** Captura por loopback do WASAPI. Sem cuidado, o loopback pega também a voz
  dos outros na chamada, e eles se ouvem de volta. O Windows 10 2004 ou mais novo permite capturar
  excluindo um processo (o próprio app); usar isso.
- **Qualidade.** Texto pequeno precisa de resolução alta e poucos quadros; vídeo e jogo precisam de
  mais quadros. Oferecer os dois perfis.
- **Privacidade.** Notificações e outras janelas aparecem na tela inteira. Indicador sempre visível
  de que a tela está sendo compartilhada, e a borda amarela do Windows avisando a captura.
- **Conteúdo protegido.** Vídeo com DRM (serviços de streaming) e algumas janelas aparecem pretas.
  É do sistema, não dá para contornar.
- **HDR, várias telas com escalas diferentes e janela minimizada** precisam de teste próprio.
- **Custo e consumo.** Como o vídeo, porém em resolução maior. A meta de consumo precisa de um
  cenário próprio.
- **Web congelada.** A web não vê a tela compartilhada.

## Possíveis impossibilidades

Capturar conteúdo protegido por DRM: impossível, de propósito do sistema.

## Muda o que já existe

Nada. É uma faixa a mais na mesma sala.

## Plano de testes

Automatizados:

- Lista de monitores e janelas para o seletor (com uma fonte de teste, sem depender da tela real).
- Escolha do perfil (texto ou movimento) virando resolução e taxa certas.

Funcional (`scripts/teste-compartilhamento-de-tela.ps1`): compartilhar a tela inteira e uma
janela; trocar de janela sem parar; fechar a janela compartilhada e ver o compartilhamento parar
sozinho; compartilhar com o som e confirmar que os outros não ouvem a própria voz de volta; parar
pelo atalho; dois monitores com escalas diferentes; quem assiste entra no meio e vê a tela.

Medição: cenário novo no `scripts/medir.ps1` compartilhando a tela, de quem manda e de quem assiste.

Regressão: a comum, mais o teste da chamada de vídeo (câmera e tela juntas) e a voz com a web na
mesma sala.
