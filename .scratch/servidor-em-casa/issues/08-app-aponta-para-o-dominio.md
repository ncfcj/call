# O app desktop passa a usar o domínio, ainda servido pelo Render

Status: needs-triage
Tipo: código (`desktop/src/main.rs`) e painel do Render e do Cloudflare (pelo dono)
Blocked by: 01

## Por quê

Trocar o endereço do app antes de trocar o servidor: a virada passa a ser só DNS, e o rollback
também, sem depender de uma release nem de os apps já terem se atualizado.

## O que fazer

- Pelo dono:
  - no Render, adicionar `call.<domínio>` como domínio próprio do serviço;
  - no Cloudflare, o CNAME para `call-70hr.onrender.com`, **sem proxy** (nuvem cinza) e TTL de 60 s;
  - no Render, `WEB_ORIGIN` com as duas origens: `https://call-70hr.onrender.com,https://call.<domínio>`.
- No código:
  - `DEFAULT_API_URL = "https://call.<domínio>"`;
  - o comentário dizendo que o domínio é do dono e que mudar o servidor não exige release.
- Versão: PATCH. O app novo fala com o mesmo servidor.
- Release só com o pedido do dono.

## Como conferir

- `https://call.<domínio>/health` responde pelo Render.
- O app compilado entra, conversa e liga, com `CALL_API_URL` vazio.
- Um app já logado na versão anterior continua logado depois de atualizar (o cookie salvo é
  devolvido à URL nova).
