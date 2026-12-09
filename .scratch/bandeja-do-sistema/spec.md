# O app na bandeja do sistema

Status: needs-triage
Prioridade: média (32; importante, não urgente) — pedido seu; sem ela, fechar a janela perde mensagens e chamadas
Depende de: nada. Conversa com a spec de sessão e 2FA do login, que está sendo escrita em paralelo
(ver "Sair da conta e a sessão").
Ajuda: `chamada-privada` (com o app na bandeja, a chamada toca mesmo com a janela fechada).

Pedido do dono (09/12/2026): "adicionar o app à barra de tarefas perto do relógio do Windows, com as
opções de maximizar o app e deslogar da conta". Os itens marcados **[palpite]** são sugestões desta
spec, não pedidos; ficam para o dono confirmar na triagem.

## Como é hoje

Conferido no código em 09/12/2026 (v0.23.2):

- **Não há ícone na bandeja.** O Call só aparece na barra de tarefas, com o ponto vermelho das
  mensagens privadas não lidas pintado no botão da janela (`desktop/src/taskbar.rs`, o overlay do
  `ITaskbarList3`).
- **O X fecha o app.** `exit_on_close_request(false)` só existe para o `Message::CloseRequested`
  (`desktop/src/main.rs`) instalar a atualização baixada antes do `iced::exit()`.
- **Sair da conta já existe**, em Configurações > Conta (botão "Sair da conta", `chat::Msg::Logout`).
  O `update` apaga o cookie do Cofre de Credenciais do Windows (`desktop/src/session.rs`), sai da
  voz, volta para a tela de entrada e chama `POST /auth/logout`, que revoga a sessão no servidor.
- **A sessão fica salva entre aberturas:** o cookie de refresh (30 dias, rotativo, com detecção de
  reuso em `server/src/auth/refresh.rs`) vai para o cofre, e o app entra sozinho na próxima
  abertura.
- **Não há trava de instância única.** Abrir o Call de novo abre um segundo processo.

## Objetivo

Enquanto o Call estiver aberto, um ícone dele fica na bandeja do Windows, perto do relógio. Pelo
ícone a pessoa traz a janela de volta e sai da conta sem precisar abrir as Configurações.

## Escopo

### 1. O ícone

- Aparece ao abrir o app e some ao fechar. Usa o mesmo desenho do ícone da janela
  (`assets/icon-64.rgba`), no tamanho pequeno da escala da tela.
- Dica ao passar o mouse: "Call" e, com sessão aberta, o `@` de quem está entrado.
- Clique esquerdo (ou duplo clique, ver "Pontos abertos") **abre o Call**: o mesmo que o item
  "Abrir o Call" do menu.
- **[palpite]** O ponto das mensagens privadas não lidas também aparece no ícone da bandeja,
  reaproveitando o `dot_bits` do `taskbar.rs`.

### 2. O menu do botão direito

| Item | Quando aparece | O que faz |
| --- | --- | --- |
| **Abrir o Call** | Sempre | Mostra a janela, tira do minimizado e traz para a frente com foco |
| **Sair da conta** | Só com sessão aberta | O mesmo caminho do botão de Configurações > Conta |
| — (separador) | | |
| **Fechar o Call** [palpite] | Sempre | Encerra o app (o mesmo do X de hoje, com a atualização instalando na saída) |

- **"Maximizar"** foi lido como "trazer a janela de volta": se a janela estava maximizada, volta
  maximizada; se estava num tamanho menor, volta nesse tamanho. Forçar sempre o maximizado
  atrapalharia quem usa a janela pela metade da tela. Se o dono quiser mesmo o maximizado sempre,
  é uma linha a mais (`window::maximize`).
- Os nomes seguem o português do resto do app ("Sair da conta" é o texto do botão que já existe).
  A refatoração visual (`refatoracao-visual`) pode trocar "servidor" por "grupo", mas nenhum item
  deste menu usa a palavra.

### 3. Sair da conta pela bandeja

- Chama o mesmo `chat::Msg::Logout`: apaga o cofre, sai da chamada, volta à tela de entrada e
  revoga no servidor. Nada de lógica nova de sessão no menu.
- **[palpite]** Depois de sair, a janela aparece com a tela de entrada, para a pessoa ver que saiu.
  Se a janela estava escondida na bandeja, ela volta.
- **[palpite]** Numa chamada, pede confirmação antes ("Sair da conta encerra a chamada"), porque o
  menu da bandeja fica a um clique errado de "Abrir o Call". Fora da chamada, sai direto, como o
  botão das Configurações.
- Na tela de entrada o item some (ou fica desabilitado, o que o `muda` deixar mais simples).

### 4. Fechar a janela: esconder na bandeja ou sair [palpite]

O pedido não fala do X. A spec anterior (needs-triage) propunha que o X esconda a janela e o app
continue na bandeja, recebendo mensagens e chamadas. Fica como sugestão, em duas fases:

- **Fase 1 (o pedido):** ícone e menu, com o X fechando o app como hoje. Pequeno, e não mexe na
  atualização.
- **Fase 2 [palpite]:** uma opção em Configurações, "Fechar a janela deixa o Call na bandeja".
  Sugestão: **ligada por padrão**, já que a sessão fica salva e o normal num app de chamada é
  continuar ouvindo o toque. Na primeira vez que a janela for para a bandeja, um balão do Windows
  avisa "O Call continua aberto aqui". Com ela ligada:
  - o X esconde a janela (`window::set_mode(Hidden)`), e só o **Fechar o Call** do menu encerra;
  - a chamada privada toca com a janela escondida, e atender traz a janela de volta;
  - a atualização baixada instala no **Fechar o Call** (o `How::OnClose` de hoje sai do
    `CloseRequested` e vai para o item do menu), e o aviso "Reiniciar para atualizar" continua;
  - abrir o Call de novo (atalho do Windows) com ele na bandeja precisa trazer a janela que já
    existe, e não abrir um segundo processo. Isso pede a **trava de instância única** que hoje não
    existe (um mutex nomeado, e a segunda instância avisa a primeira e sai).

### 5. Chamada pelo menu [palpite]

Durante uma chamada, dois itens a mais no topo do menu, para não precisar abrir a janela:

- **Silenciar o microfone** (marcado quando silenciado), o mesmo botão da barra de voz;
- **Sair da chamada**.

Se a Fase 2 entrar, a dica do ícone também pode dizer "Na chamada: <canal>".

## Sair da conta e a sessão

O dono quer que a pessoa continue entrada até sair da conta de propósito, pelo app (decisão da
thread "Especificar e-mail com 2FA no login", cuja spec está sendo escrita agora). Esta spec segue
isso:

- **O "Sair da conta" da bandeja é um dos caminhos explícitos de saída**, ao lado do botão de
  Configurações > Conta. Os dois chamam o mesmo código, então o que a spec de sessão mudar no
  logout (revogar a família de refresh, apagar o cofre, o que for de 2FA) vale para os dois sem
  trabalho a mais aqui.
- **Fechar o Call, pelo X ou pelo menu, não sai da conta.** O cookie continua no cofre, como hoje.
- Esconder na bandeja (Fase 2) também não mexe na sessão: o WebSocket e o refresh seguem rodando.
- Se a spec de sessão trocar o prazo de 30 dias por algo que só termina no logout, nada aqui muda.
  Se ela criar um "sair de todos os aparelhos", ele fica nas Configurações, não no menu da bandeja.

## Como fazer

- **Biblioteca:** `tray-icon` 0.28 (dez/2026), com os menus do `muda` 0.22. É dos mesmos autores do
  `global-hotkey` 0.11 que o app já usa (`desktop/src/ptt.rs`). Puxa o `windows-sys` 0.60 ou 0.61,
  que convive com o `windows` 0.62 do app. Conferir no `cargo deny` antes.
- **Thread:** no Windows, o ícone precisa ser criado na thread que roda o laço de mensagens, que é
  a do winit. Criar no `boot` ou num `window::run`, como o `GlobalHotKeyManager` é registrado hoje
  ("precisa rodar na thread da janela"), e guardar o `TrayIcon` no `State` para ele não sumir.
- **Eventos:** os cliques chegam pelo `TrayIconEvent::receiver()` e pelo `MenuEvent::receiver()`.
  O padrão do `ptt::events` serve (uma `Subscription` que esvazia a fila), mas a bandeja fica
  ligada o tempo todo, então trocar a espera de 20 ms por `set_event_handler` mandando para um
  canal do tokio, para não acordar o app à toa (o mapeamento de performance de 08/12 pede menos
  updates, não mais).
- **Abrir o Call:** `window::set_mode(Windowed)`, `window::minimize(false)` e
  `window::gain_focus`. O Windows às vezes nega o foco a quem está em segundo plano; o clique na
  bandeja conta como interação, então deve passar, mas conferir no teste.
- **Itens que mudam** (Sair da conta só com sessão; itens da chamada): atualizar o menu quando o
  `Screen` muda e quando a voz entra ou sai, não a cada `update`.
- Fora do Windows o módulo não faz nada, como o `taskbar.rs`.

## Muda o que já existe

- Fase 1: só acrescenta. O X, a atualização e a sessão continuam como hoje.
- Fase 2: o X deixa de fechar o app, a instalação ao fechar muda para o menu, e entra a trava de
  instância única.

## Plano de testes

- Unitário: o menu certo para cada estado (sem sessão, com sessão, na chamada), numa função pura
  que monta a lista de itens.
- Funcional (`scripts/teste-desktop-bandeja.ps1`, guia manual como os outros `teste-desktop-*`):
  - o ícone aparece ao abrir e some ao fechar, sem sobrar ícone fantasma;
  - minimizar, clicar no ícone e a janela voltar no tamanho de antes, com foco;
  - Sair da conta pelo menu: a tela de entrada aparece, e ao reabrir o app ele **não** entra sozinho;
  - fechar e reabrir sem sair da conta: ele entra sozinho (a sessão não foi tocada);
  - Sair da conta numa chamada: a confirmação aparece e a chamada encerra;
  - Fase 2: fechar pelo X, a mensagem chegar e o ponto aparecer, a chamada tocar e atender pela
    janela que volta, Fechar o Call pelo menu e a atualização instalar nele, abrir o atalho com o
    app na bandeja e a mesma janela voltar.
- Regressão: `teste-desktop-atualizacao-silenciosa.ps1`, `teste-desktop-janela.ps1` e
  `teste-desktop-mensagens-privadas.ps1` (o ponto da barra de tarefas).

## Pontos abertos para a triagem

1. O clique esquerdo abre o Call com um clique ou com duplo clique? Sugestão: um clique.
2. "Abrir o Call" volta ao tamanho de antes (sugestão) ou sempre maximizado?
3. Entra o **Fechar o Call** no menu? Sugestão: sim, já na Fase 1.
4. Fase 2 (o X esconder na bandeja) entra agora, depois ou não entra? Se entrar, ligada ou
   desligada por padrão?
5. Os itens da chamada (silenciar, sair da chamada) entram?
6. **Iniciar com o Windows** continua fora desta spec, como decisão à parte.
