# Desktop: restrições do canal e caixa de mensagem desligada

Status: ready-for-human
Depende de: 04

## O que fazer

- **Menu do canal de texto:** um item "Restrições" para quem pode mudar.
  - Uma lista de cargos e de pessoas, cada um com "escrever" e "modificar" para marcar.
  - Salva com o `PUT /channels/{id}/restrictions`.
- **Quem não pode escrever:** a caixa de mensagem fica desligada, com "Você não pode escrever neste
  canal" (`can_send` do canal).
- **Atualização:** o `CHANNEL_PERMISSIONS_UPDATE` faz o app pedir os canais de novo.

## Como conferir

Script `scripts/teste-desktop-restricoes.ps1` com duas contas:

- restringir o cargo de membro num canal desliga a caixa na hora para o membro, e só naquele
  canal;
- tirar a restrição religa a caixa;
- restringir só a pessoa funciona igual.

## Comments

- O menu do canal (botão direito num canal de texto) só abre para quem pode restringir o cargo
  de membro: o dono, ou um moderador com o interruptor. No diálogo, as linhas que você não pode
  mudar ficam com as caixas desligadas; elas vão no `PUT` como estavam.
- A regra de quem muda cada linha e a edição da lista ficam em `desktop/src/moderation.rs`
  (`can_restrict` e `set_deny`), com testes de unidade.
- O app pede os canais de novo no `CHANNEL_PERMISSIONS_UPDATE` e também quando o seu cargo muda
  (`GUILD_MEMBER_UPDATE` seu), porque o cargo muda o `can_send`.
- `can_modify` ainda não aparece: editar e apagar mensagens não existe no app.
- O script usa três contas na parte 1 (você, o rui e a lia), para mostrar que restringir uma
  pessoa não pega nos outros membros.
- O diálogo tem duas tabelas: CARGO (membros e moderadores) e PESSOA (cada membro, menos o
  dono), cada uma com as colunas "não escreve" e "não modifica".
- Script: `scripts/teste-desktop-restricoes.ps1`.
