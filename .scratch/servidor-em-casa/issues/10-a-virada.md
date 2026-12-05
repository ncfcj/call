# A virada para o PC, de uma vez

Status: needs-triage
Tipo: humano (roteiro executado pelo dono), com a release da issue 08
Blocked by: 01, 04, 05, 06, 07, 08, 09

## Antes

- O PC no ar e conferido (`scripts\conferir-call-pc.ps1` com "Tudo certo"), na mesma versão do
  Render (`deploy/wsl/atualizar.sh`).
- O túnel (issue 05) e o monitor (issue 07) prontos. O backup (issue 06) ligado.
- O PR da issue 08 na `main`, sem a release ainda.
- Data e janela avisadas aos amigos. Sem o ensaio, o tempo da cópia só se sabe na hora; o banco é
  pequeno, então a conta é de minutos.

## Roteiro

1. **Congelar o Render:** suspender o serviço no painel do Render. A partir daqui, nada escreve no
   Neon.
2. **Copiar o banco**, no Ubuntu:

   ```bash
   cd ~/call/deploy/wsl
   docker compose stop server
   read -rs ORIGEM_URL && export ORIGEM_URL
   ./migrar-banco.sh --substituir
   docker compose start server
   ```

   Ele termina com "Migração concluída": as contagens e a migration mais recente batem. Anote os
   tempos.
3. **O endereço:** no painel do túnel, o nome público `callserver.com.br` para `http://server:3000`.
   Conferir `https://callserver.com.br/health`.

   **O webhook do LiveKit:** no painel do LiveKit Cloud (Settings → Webhooks), trocar a URL de
   `https://call-70hr.onrender.com/livekit/webhook` para `https://callserver.com.br/livekit/webhook`.
   Sem isso, o servidor no PC não fica sabendo quem entrou ou saiu da voz, nem de sala encerrada.
   A assinatura não muda: o PC confere com a mesma `LIVEKIT_API_KEY` e o mesmo
   `LIVEKIT_API_SECRET` do Render, que o `instalar.sh` já pôs no `call.env`.
4. **Testar com o app atual, antes da release.** Feche o Call (inclusive na bandeja) e abra-o
   apontado para o domínio:

   ```powershell
   $env:CALL_API_URL = "https://callserver.com.br"; & "$env:LOCALAPPDATA\Call\call-desktop.exe"
   ```

   Se o executável não estiver aí: botão direito no atalho do Call → "Abrir local do arquivo".

   Com a `CALL_API_URL`, o app pede login: a sessão salva é a do endereço do Render.

   Confira o login com a sua conta, servidores, canais e mensagens antigas, uma mensagem nova e a
   voz.
5. **Ponto de decisão: fica ou volta?** Até aqui, os amigos ainda estão no Render congelado. Voltar
   é só reativar o Render; o que você escreveu no teste se perde.
6. **A release da issue 08**, pedida pelo dono. Os apps dos amigos se atualizam ao abrir (a
   atualização vem do GitHub, não da API) e passam a falar com o PC.
7. Avisar os amigos.

## A volta

- **Antes da release (passo 5):** reativar o Render e voltar o webhook do LiveKit para o
  endereço do Render. O Neon não mudou desde o congelamento.
- **Depois da release, com escritas no PC:**
  1. `docker compose stop server`;
  2. `DESTINO_URL` de um branch novo do Neon e `migrar-banco.sh --volta`;
  3. o Render apontado para o branch novo e reativado;
  4. uma release que volte o `DEFAULT_API_URL` para o Render, ou o domínio adicionado no Render.

## Depois

- Apagar o serviço do Render, pelo dono. Apagar o Neon depois do prazo (proposta: 14 dias, como
  rede para a volta).
- Remover ou marcar como antigos o `render.yaml`, o `deploy/` da VM e o `scripts/deploy.ps1`.
- Atualizar o `README.md`, o `Plano de MVP.md` e a spec `api-gateway`, e o padrão do `-Api` dos
  `scripts\teste-desktop-*.ps1`, que ainda apontam para o Render.
- Apagar da pasta dos backups os `migracao-*.dump`, quando o prazo terminar.
- O LiveKit no PC (issue 12), com o Call já estável no PC.

## Comments

### Mudou em 05/12/2026

O dono decidiu virar de uma vez (decisão 8), sem o ensaio e sem a release antecipada. O teste com
o app atual e a `CALL_API_URL` faz o papel do ensaio, já no banco de verdade e antes de os amigos
mudarem.
