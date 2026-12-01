# Desktop: menus de moderação, selo de cargo e aba Moderação

Status: ready-for-agent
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
