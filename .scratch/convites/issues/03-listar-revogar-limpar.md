# Convites ativos, histórico, observação e revogar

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

### 06/12/2026 — 2ª rodada, depois do primeiro teste

- O teste rodou o app antigo: o `cargo build` falhou com o Call aberto (exe travado) e o script
  seguiu. Agora ele para com o aviso.
- Pedidos: observação ao gerar (até 100 caracteres, coluna `note`); histórico no diálogo com o
  vencimento, os usos que restam e a observação, os ativos em cima (do que vence antes) e os
  outros embaixo (do que venceu por último); o convite gerado não some ao trocar de modo.
- Para o histórico: revogar marca `revoked_at` e vence na hora, sem apagar; o expurgo só apaga
  30 dias depois do vencimento. O `GET` devolve o histórico inteiro (até 200), e o app separa os
  ativos.

### 06/12/2026 — 3ª rodada, diálogo mais limpo

- O histórico sumia ao clicar em Com prazo: o diálogo passava da altura da janela. Os ativos e o
  histórico saíram para o modal "Convites criados (n)", aberto por um botão no de gerar; Esc ou
  clique fora fecham só ele.
- O código gerado não aparece mais no diálogo: vai direto para a área de transferência, com o
  aviso verde "Convite criado e copiado".
- 4ª rodada: o aviso mostra o código e fica 30 segundos. O clique fora deixou de fechar os
  diálogos (desfaz o da 6d), inclusive o de Novidades; o Esc continua.
