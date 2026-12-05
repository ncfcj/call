# Cloudflare Tunnel como contêiner do compose

Status: ready-for-human
Tipo: configuração no git (o serviço `cloudflared` no `deploy/wsl/compose.yaml`); painel e token
pelo dono
Blocked by: 01, 04

## O que fazer

- No painel do Cloudflare (Zero Trust → Networks → Tunnels), o dono cria um túnel do tipo
  `cloudflared` e copia o token para o `call.env` (`TUNNEL_TOKEN`). O token não vai para o git nem
  para o chat.
- No compose, o serviço `cloudflared`: imagem `cloudflare/cloudflared` com a versão fixada,
  `command: tunnel --no-autoupdate run`, `TUNNEL_TOKEN` do `call.env`, `restart: unless-stopped`.
- No painel, o nome público `teste.callserver.com.br` (ensaio) e, na virada, `callserver.com.br` para
  `http://server:3000`.
- No `LEIA.md`: o firewall do Windows sem regra nova, o WSL fora do modo "mirrored" e nenhum
  `netsh portproxy`.
- Rodar o `scripts/teste-origem.ps1` e o `scripts/teste-rate-limit.ps1` contra `teste.callserver.com.br`.

## Como conferir

- `https://teste.callserver.com.br/health` responde com certificado válido.
- Um `Origin` de fora leva 403, no HTTP e no WebSocket.
- O WebSocket fica aberto mais de 10 minutos parado (só o heartbeat).
- O log do servidor mostra o IP público de quem chamou, e não o IP do contêiner do `cloudflared`.
- Um `cf-connecting-ip` falso mandado pelo cliente é sobrescrito pelo Cloudflare.

## Comments

### Mudou em 05/12/2026

- O serviço `cloudflared` está no compose, no perfil `tunel`, com a imagem fixada
  (`cloudflare/cloudflared:2026.12.0`) e um healthcheck (`cloudflared tunnel ready`).
- O token fica em `~/call-env/tunnel.env`, e não no `call.env`: só o `cloudflared` o recebe, e o
  server não. O `comum.sh` liga o perfil quando o arquivo existe. Roteiro: seção 3.7 do `LEIA.md`.
- `scripts/teste-tunel.sh` confere o perfil, o token só no `cloudflared` e o `cloudflared` lendo o
  token. O túnel de verdade se confere pelo `https://teste.callserver.com.br/health`.
- O "WSL fora do modo mirrored" vale até o LiveKit no PC (issue 12), que pede o mirrored.
