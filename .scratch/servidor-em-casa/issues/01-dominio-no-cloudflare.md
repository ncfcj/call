# Domínio próprio com o DNS no Cloudflare

Status: ready-for-human
Tipo: humano (compra e painel; nada no git)
Blocked by: nenhuma

## O que fazer

- O dono escolhe e compra o domínio (decisão 1 da spec). Um `.com.br` no registro.br ou um `.com`
  no próprio Cloudflare Registrar.
- Adicionar o domínio a uma conta do Cloudflare (plano grátis) e trocar os nameservers no
  registrador.
- Ainda sem registro para `callserver.com.br`: ele nasce no túnel, no passo 3 da virada (issue 10).

## Como conferir

- O painel do Cloudflare mostra o domínio como "Active".
- `Resolve-DnsName -Type NS callserver.com.br` responde com os nameservers do Cloudflare.

## Comments

### Decisões do dono (05/12/2026)

- Um `.com.br` no registro.br, com os nameservers trocados para os do Cloudflare (decisão 1).
- Comprado: `callserver.com.br`. O Call fica no próprio domínio, sem subdomínio.
- O domínio veio com DNSSEC ligado no registro.br: apagar o DS junto com a troca dos nameservers,
  ou o domínio para de resolver. Ligar o DNSSEC de novo pelo Cloudflare depois de "Active".
