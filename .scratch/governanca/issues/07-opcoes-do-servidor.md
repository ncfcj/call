# Desktop: opções do servidor e transferência de titularidade

Status: ready-for-human
Depende de: 05

## O que fazer

- **Menu do ícone do servidor:** o botão direito no ícone abre as opções.
  - "Configurações do servidor" abre a aba Servidor.
  - O dono vê "Transferir titularidade" e "Excluir servidor"; os outros, "Sair do servidor".
- **Aba Servidor** nas Configurações (no lugar da aba Moderação):
  - sair do servidor, ou excluir, só para o dono;
  - transferir a titularidade para outro membro, só para o dono;
  - a seção de moderação, só para o dono e os moderadores.
- **Servidor:** `PUT /guilds/{id}/owner` passa o servidor para um membro (só o dono).
- **Eventos:** `GUILD_UPDATE` quando o servidor muda e `GUILD_DELETE` quando é excluído.

## Como conferir

Script `scripts/teste-desktop-servidor.ps1` com o app e dois robôs:

- o menu do ícone mostra as opções certas para o dono e para um membro;
- transferir faz do outro o dono, e você vira membro comum;
- a moderação aparece só para o dono e os moderadores;
- sair e excluir pedem confirmação, e quem está num servidor excluído recebe um aviso.

## Comments

- O dono antigo vira membro comum. Se quiser, o novo dono o nomeia moderador.
- Transferir para quem não é membro, ou para si mesmo, dá 422. Só o dono transfere (403 para os
  outros). A transferência fica no log de moderação como `transfer`.
- "Transferir titularidade" no menu abre a aba Servidor, onde se escolhe o membro.
- Sair agora pede confirmação, como excluir.
- O moderador vê a seção de moderação só para ler: os interruptores e o "Destituir" ficam
  desligados.
- O `GUILD_UPDATE` sai também ao renomear e ao mudar os interruptores, então um moderador vê a
  mudança na hora. Clients antigos ignoram os dois eventos novos.
- Script: `scripts/teste-desktop-servidor.ps1`.
