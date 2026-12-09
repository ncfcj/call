# Acesso à tela compartilhada (estilo AnyDesk e TeamViewer)

Status: needs-triage
Prioridade: baixa (25; nem urgente nem importante) — depende do compartilhamento de tela; risco de segurança alto
Depende de: `compartilhamento-de-tela`
Bloqueia: `jogo-remoto` (reaproveita a permissão e o envio de comandos)

## Objetivo

Quem compartilha a tela (o host) dá a uma pessoa que está assistindo o controle do mouse e do
teclado do seu computador. O host autoriza cada sessão e pode tirar o acesso na hora.

> Pergunta em aberto: "acesso ao conteúdo da tela" é isso (controlar o computador) ou outra coisa,
> como anotar ou apontar na tela sem controlar? Esta spec assume o controle, a ideia anotada antes
> no plano. Confirmar ao aprofundar.

## Escopo inicial

- Pedir o controle (quem assiste) e liberar ou negar (o host), uma pessoa por vez.
- Mouse (mover, clicar, rolar) e teclado sobre a tela compartilhada.
- Indicador sempre visível no host de quem está controlando, e um atalho local que corta o acesso
  na hora.

## Pontos de atenção

- **Segurança é o centro da funcionalidade.** Controle remoto é acesso total ao computador do host.
  Regras mínimas: nunca liberar sem um clique do host; a liberação vale só para aquela sessão de
  compartilhamento; o atalho de corte é local e nenhum comando remoto o desliga; o acesso cai
  sozinho ao parar o compartilhamento ou sair da chamada; comandos só são aceitos de quem foi
  liberado (conferir a identidade do LiveKit, não um campo da mensagem).
- **Envio dos comandos.** Pelo canal de dados do LiveKit: confiável para cliques e teclas, sem
  garantia para o movimento do mouse. Coordenadas relativas à tela ou janela compartilhada.
- **Aplicar no host.** `SendInput` do Windows. Compartilhando só uma janela, os comandos precisam
  ficar presos a ela.
- **Teclado.** Layouts diferentes entre as duas máquinas (ABNT2 e US). Mandar códigos físicos de
  tecla ou caracteres; decidir. Atalhos do próprio convidado (Alt+Tab, tecla Windows) não chegam ao
  app dele sem um gancho de teclado.
- **Latência.** Passa pelo SFU, então há um atraso perceptível. Serve para ajudar alguém e para
  trabalho, não para jogo (isso é o `jogo-remoto`).
- **Web congelada.** Só funciona entre dois apps desktop.

## Possíveis impossibilidades

- **Janelas de administrador e o UAC.** O Windows não deixa um programa comum mandar comandos a
  uma janela de administrador (UIPI), e a tela do UAC, a de bloqueio e o Ctrl+Alt+Del ficam na área
  de trabalho segura, que nenhum app comum controla. Contornar exige rodar como administrador ou um
  serviço do sistema; fica fora do escopo.
- **Jogos com antitrapaça** podem ignorar ou punir comandos sintéticos.

## Muda o que já existe

Nada fora do compartilhamento de tela.

## Plano de testes

Automatizados:

- Permissão: uma máquina de estados (pedido, liberado, negado, revogado, encerrado) com teste de
  cada transição; um comando de quem não foi liberado é descartado; parar o compartilhamento
  revoga.
- Tradução de coordenadas (tela e janela, escalas diferentes) e de teclas, com casos fixos.

Funcional (`scripts/teste-acesso-a-tela.ps1`): pedir e negar; pedir e liberar; controlar o mouse e
digitar num bloco de notas do host; cortar pelo atalho local e ver os comandos pararem na hora;
parar o compartilhamento e ver o acesso cair; tentar controlar uma janela de administrador e ver
que não funciona, sem travar nada; um terceiro na chamada não consegue mandar comandos.

Regressão: a comum, mais o teste do compartilhamento de tela: sem liberação, nada muda para quem
compartilha.
