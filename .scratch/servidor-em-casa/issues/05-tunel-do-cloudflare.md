# Cloudflare Tunnel até o call-server

Status: needs-triage
Tipo: configuração no git (`deploy/windows/cloudflared.yml`, sem credencial); execução pelo dono
Blocked by: 01, 04

## O que fazer

- No PC: instalar o `cloudflared`, `cloudflared tunnel login`, criar um túnel nomeado e instalar
  como serviço. A credencial (`<id>.json`) fica no PC, fora do git; o dono guarda uma cópia com os
  backups.
- `deploy/windows/cloudflared.yml` com o modelo:
  - `teste.<domínio>` (ensaio) e, na virada, `call.<domínio>` → `http://127.0.0.1:3000`;
  - regra final `http_status:404`.
- Registrar no `LEIA.md` o firewall do Windows: nenhuma regra de entrada nova; o perfil de rede
  como na seção 1 do `LEIA.md`; nenhuma regra para 3000 e 5432.
- Rodar o `scripts/teste-origem.ps1` e o `scripts/teste-rate-limit.ps1` contra `teste.<domínio>`.

## Como conferir

- `https://teste.<domínio>/health` responde com certificado válido.
- Um `Origin` de fora leva 403, no HTTP e no WebSocket.
- O WebSocket fica aberto mais de 10 minutos parado (só o heartbeat).
- O log do servidor mostra o IP público de quem chamou, e não `127.0.0.1`.
- Um `cf-connecting-ip` falso mandado pelo cliente é sobrescrito pelo Cloudflare.
