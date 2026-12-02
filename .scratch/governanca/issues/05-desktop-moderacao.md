# Desktop: menus de moderação, selo de cargo e aba Moderação

Status: ready-for-human
Depende de: 01, 02 e 03

## O que fazer

- **Lista de membros:**
  - um selo de cargo ao lado do nome (dono e moderador);
  - quem está de timeout aparece em cinza, com o prazo.
- **Menu do botão direito no nome:** mostra só as ações que quem vê pode fazer. Elas saem de uma
  função pura, que replica o `can` com o cargo e os interruptores recebidos.
  - Expulsar, com confirmação.
  - Dar timeout, com a escolha do prazo, ou "Tirar timeout".
  - Nomear e destituir moderador, só para o dono.
- **Na voz:** o menu de volume de hoje (`volume_menu` em `desktop/src/chat.rs`) ganha "Remover da
  chamada" para quem pode.
- **Configurações do servidor:** uma aba "Moderação", só para o dono, com os quatro interruptores
  e a lista de moderadores.
- **Eventos:**
  - `GUILD_MEMBER_UPDATE` atualiza a lista;
  - `GUILD_MEMBER_REMOVE` tira a pessoa;
  - quando o expulso é você, o servidor some da barra e aparece um aviso.
- **Timeout próprio:** a caixa de mensagem desliga com "Você está de timeout até HH:MM", e o
  botão de entrar na voz também.

## Como conferir

- Teste de unidade da função do menu: cargo × interruptores × alvo dá as ações certas.
- Script `scripts/teste-desktop-moderacao.ps1` com três contas (dono, moderador e membro):
  expulsar, timeout curto, remover da chamada e ligar e desligar os interruptores.

## Comments

- A função pura é `moderation::menu` em `desktop/src/moderation.rs`, com o `can` do servidor e
  quatro testes de unidade (dono, moderador com e sem interruptor, membro, timeout vencendo).
- O menu de um membro só abre quando há alguma ação; expulsar pede confirmação no próprio menu,
  e "Dar timeout" abre a escolha do prazo.
- "Remover da chamada" aparece no menu de volume, que só existe para quem está na sua chamada.
  O script não cobre esse item (pediria duas pessoas reais na voz); a rota é coberta pelo
  `teste-timeout.ps1`.
- Os interruptores não têm evento: um moderador só vê o que o dono ligou ou desligou ao abrir o
  app de novo. O servidor confere de qualquer jeito e mostra o erro.
- De carona: o `teste-desktop-expulsar.ps1` lia `.id` dos membros (é `.user.id`).
- Script: `scripts/teste-desktop-moderacao.ps1`.
