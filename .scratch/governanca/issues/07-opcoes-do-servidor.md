# Desktop: opções do servidor e transferência de titularidade

Status: resolved
Depende de: 05

## O que fazer

- **Menu do ícone do servidor:** o botão direito no ícone abre as opções.
  - "Configurações do servidor" abre a aba Servidor.
  - O dono vê "Excluir servidor"; os outros, "Sair do servidor". (0.16.0: o dono também vê
    "Sair do servidor", que pede para escolher o novo dono antes; o botão da coluna de canais
    saiu.)
- **Aba Servidor** nas Configurações (no lugar da aba Moderação):
  - sair do servidor, ou excluir, só para o dono;
  - transferir a titularidade, só para o dono: um botão abre a lista de membros, você escolhe
    um e clica em Transferir;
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
- Depois do primeiro teste, a pedido: a transferência ficou só nas Configurações, num diálogo
  com a lista de membros, e as Configurações viraram um diálogo por cima do app (a lista de
  membros continua à vista atrás).
- O primeiro teste falhou porque o servidor rodando era a v0.5.0, sem a rota de transferência.
  O script agora para no início se a versão do servidor não for a do `Cargo.toml`, e os robôs
  fazem login de novo antes de cada passo (o access token dura 15 minutos).
- Sair agora pede confirmação, como excluir.
- O moderador vê a seção de moderação só para ler: os interruptores e o "Destituir" ficam
  desligados.
- O `GUILD_UPDATE` sai também ao renomear e ao mudar os interruptores, então um moderador vê a
  mudança na hora. Clients antigos ignoram os dois eventos novos.
- Segunda rodada, a pedido:
  - na aba Servidor, "Excluir servidor" (ou "Sair") fica colado à direita do nome, e
    "Transferir titularidade" e "Moderação" ficam lado a lado;
  - a moderação virou um diálogo próprio, com os interruptores e a lista de membros para nomear
    ou destituir moderadores; a lista dele e a da transferência têm busca por nome;
  - as Configurações ficaram maiores (620x580);
  - o servidor manda `GUILD_MEMBER_ADD` quando alguém entra por convite (só na primeira vez), e
    a lista de membros de todos se atualiza sozinha; a saída já vinha no `GUILD_MEMBER_REMOVE`;
  - "Convite copiado" virou um aviso verde claro no canto de cima à direita, que some em uns
    2 segundos;
  - a barra de canais ganhou um tom abaixo do chat, os menus do botão direito e as listas dos
    dropdowns um tom mais escuro, e os diálogos borda e sombra.
- Terceira rodada, a pedido: "Expulsar" é o último item do menu do botão direito num membro,
  a aba Áudio tem mais espaço entre as opções, e o Sobre perdeu o texto de descrição.
- Quarta rodada, a pedido: "Excluir servidor" (ou "Sair") voltou para o fim da aba Servidor,
  logo acima do Fechar; e trocar de servidor fecha o diálogo de criar ou entrar num servidor.
- Quinta rodada, a pedido: o diálogo de adicionar servidor foi refeito no estilo dos outros
  (duas seções com dica, um "ou" no meio, Criar e Entrar só ligam com algo escrito, e um botão
  Cancelar). Ele continua no lugar do chat, não por cima, para o clique noutro servidor fechá-lo.
- Sexta rodada, a pedido: "Excluir servidor" (ou "Sair") fica logo abaixo de "Transferir
  titularidade" e "Moderação", não mais no fim da aba.
- A skill frontend-design não carregou nesta sessão (o plugin foi ativado depois de ela
  começar); o visual seguiu as cores que o app já usa.
- Script: `scripts/teste-desktop-servidor.ps1`.
