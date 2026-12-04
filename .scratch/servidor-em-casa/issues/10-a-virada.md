# A virada para o PC

Status: needs-triage
Tipo: humano (roteiro no `LEIA.md`, executado pelo dono)
Blocked by: 04, 05, 06, 07, 08, 09

## Antes

- A release da issue 08 saiu há alguns dias, e a maioria dos apps já atualizou.
- Data e janela avisadas aos amigos. O tempo vem do ensaio.
- O último backup do PC (vazio) e o do Neon (um `pg_dump` normal) guardados.

## Roteiro

1. Suspender o serviço no Render (escrita congelada).
2. `docker compose stop server` no PC e `deploy/wsl/migrar-banco.sh` do Neon para o banco `call`;
   as contagens precisam bater.
3. `docker compose up -d` e conferir o `/health` por `teste.<domínio>`.
4. No painel do túnel, o nome público `call.<domínio>` para `http://server:3000`: o Cloudflare
   troca o CNAME do Render para o túnel.
5. Login, mensagem e voz pelo app.
6. **Ponto de decisão:** fica ou volta? Antes de liberar o uso, voltar é só DNS.
7. Avisar os amigos.

## Rollback

- Sem escritas no PC: CNAME de volta para `call-70hr.onrender.com` (sem proxy) e reativar o Render.
- Com escritas no PC: `docker compose stop server`, `migrar-banco.sh` do PC para um branch novo do Neon,
  apontar o Render para ele e voltar o CNAME.

## Depois (14 dias, ou o prazo do dono)

- Apagar o serviço do Render e o projeto do Neon, pelo dono.
- Remover ou marcar como antigos o `render.yaml`, o `deploy/` da VM e o `scripts/deploy.ps1`.
- Atualizar o `README.md`, o `Plano de MVP.md` e a spec `api-gateway`.
- Tirar a origem do Render do `WEB_ORIGIN`.
