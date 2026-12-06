# Listar e revogar convites, e apagar os vencidos

Status: ready-for-human
Prioridade: média (13)
Depende de: convites 01

## O que fazer

O que a spec deixou fora da 01:

- **Servidor:** `GET /guilds/{id}/invites` lista os convites que ainda dão entrada, do que vence
  antes ao último; `DELETE /guilds/{id}/invites/{code}` revoga um, de quem quer que o tenha gerado.
  Os dois só para o dono e os moderadores (403 para membro); código de outro servidor ou
  inexistente dá 404.
- **Limpeza:** os convites vencidos ou esgotados saem do banco na tarefa de retenção, na subida e a
  cada 6 h, junto do expurgo das mensagens.
- **Desktop:** o diálogo de Convite mostra os ativos em CONVITES ATIVOS, com as entradas usadas, e
  cada um com Copiar e Revogar.

## Como conferir

- `server/tests/invites.rs`: quem lista e revoga, a ordem, o esgotado fora da lista, o revogado
  barrando a entrada, o código de outro servidor e o expurgo.
- `scripts/teste-desktop-convites-ativos.ps1`.

## Comments

### 06/12/2026 — implementado, v0.19.0

- Sem evento no WebSocket: quem está com o diálogo aberto vê a lista de quando abriu. Revogar um
  que outro moderador já revogou dá 404, e a linha some do mesmo jeito.
