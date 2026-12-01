# Desktop: restrições do canal e caixa de mensagem desligada

Status: ready-for-agent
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
