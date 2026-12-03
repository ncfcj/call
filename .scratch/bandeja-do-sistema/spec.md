# O app na bandeja do sistema

Status: needs-triage
Prioridade: a definir na triagem
Depende de: nada
Ajuda: `chamada-privada` (com o app na bandeja, a chamada toca mesmo com a janela fechada).

## Objetivo

Fechar a janela (o X) não encerra o Call: ele continua rodando na bandeja do sistema, perto do
relógio, e segue recebendo mensagens e chamadas. Para sair de verdade, a pessoa usa o menu do
ícone da bandeja.

## Escopo inicial

- **O X esconde a janela.** O ícone na bandeja reabre a janela com um clique, e o botão direito
  abre um menu com **Abrir** e **Sair**.
- Com a janela escondida:
  - a chamada privada toca, com o som, e a janela volta ao atender;
  - o ícone da bandeja mostra o ponto de mensagem não lida.
- **Uma opção nas Configurações**, "Fechar a janela deixa o Call na bandeja". Ligada por padrão,
  ou desligada? Decidir na triagem.

## Pontos de atenção

- **Atualização silenciosa.** Hoje ela instala ao fechar o app (`atualizacao-silenciosa`). Com a
  bandeja, o "fechar" vira esconder: instalar no **Sair** e oferecer a reinicialização quando
  houver versão nova.
- **Iniciar com o Windows.** É o par natural da bandeja, mas é uma decisão à parte (entrada no
  registro e opção nas Configurações).
- **Biblioteca do ícone da bandeja.** O iced não tem bandeja. O `tray-icon` (dos mesmos autores do
  `global-hotkey` que o app já usa) é o candidato; conferir como ele convive com o laço de eventos
  do winit.
- **Voz em andamento.** Fechar a janela no meio de uma chamada mantém a chamada na bandeja, ou
  pergunta?

## Muda o que já existe

O X da janela deixa de fechar o app, e a instalação da atualização ao fechar muda de lugar.

## Plano de testes

- Funcional (`scripts/teste-desktop-bandeja.ps1`):
  - fechar pelo X e o ícone ficar na bandeja;
  - uma mensagem chegar e o ponto aparecer na bandeja;
  - uma chamada tocar e atender pela janela que volta;
  - Sair pelo menu;
  - a atualização instalar no Sair.
- Regressão: `teste-desktop-atualizacao-silenciosa.ps1`.
