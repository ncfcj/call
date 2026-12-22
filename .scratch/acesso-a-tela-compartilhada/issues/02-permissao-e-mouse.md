# Permissão, mouse, teclado e corte no app

Status: ready-for-human
Prioridade: média
Depende de: a etapa 1, no Nexus (PR 15 de ncfcj/nexus), com o deploy feito

Pedir, permitir ou recusar, oferecer, cortar pela faixa ou pelo atalho, e mover, clicar, arrastar e
rolar. Ver a spec, "Ordem do trabalho", item 2. O corte sai junto do mouse.

## Entregue (v0.28.0)

- As regras em `desktop/src/remote.rs`, testadas no Linux; o mouse, a faixa e o atalho em
  `desktop/src/remote/windows.rs`.
- O teclado vai pelo código físico, com um gancho que só existe durante o controle. Clicar na imagem
  o leva; clicar fora ou Ctrl+Alt+Shift+Q o traz de volta. O Push-to-Talk também vai para o outro
  lado enquanto isso.
- A prioridade do host vale para o mouse e o teclado dele (pausa de 1 s).
- O ajudante de administrador, `desktop/src/remote/admin.rs`: mouse, teclado, faixa e atalho num
  processo elevado, ligado ao app por dois canais que conferem quem está do outro lado.
- Na tela cheia, controlando, os botões da chamada vão para a beirada de cima: embaixo fica a barra
  de tarefas do outro computador.

## Falta conferir no Windows

`scripts/teste-controle-remoto.ps1`, com dois computadores. Medir também o atraso do clique até a
imagem mudar (meta: 100 ms na rede local).
