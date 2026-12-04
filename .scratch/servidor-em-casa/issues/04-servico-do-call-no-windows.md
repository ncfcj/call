# O call-server como serviço do Windows, com deploy e rollback

Status: needs-triage
Tipo: código e scripts (`deploy/windows/`, `scripts/deploy-pc.ps1`); execução pelo dono no PC
Blocked by: 02, 03

## O que fazer

- `deploy/windows/call-server.xml` para o WinSW:
  - início automático atrasado, dependendo do serviço do Postgres;
  - reinício ao cair;
  - parada por Ctrl+C com prazo de 10 s antes de matar (conferir na documentação do WinSW como se
    configura);
  - conta sem privilégio (`NT AUTHORITY\LocalService` ou uma conta local própria);
  - pasta de trabalho `C:\Call` (onde fica o `.env`) e log em `C:\Call\logs` com rotação por
    tamanho.
- `deploy/windows/call.env.example`, com o mesmo modelo do `deploy/call.env.example`:
  - `PREENCHA` nos segredos;
  - `BIND_ADDR=127.0.0.1:3000`;
  - `WEB_ORIGIN=https://call.<domínio>`;
  - `CLIENT_IP_HEADER=cf-connecting-ip` (só com o túnel; veja a spec).
- `deploy/windows/instalar.ps1`, rodado no PC como administrador, espelhando o `instalar.sh`:
  - cria `C:\Call`;
  - gera o `JWT_SECRET` no `.env` na primeira vez;
  - restringe a permissão do `.env` (só Administradores e a conta do serviço);
  - recusa seguir se ainda houver `PREENCHA`;
  - instala ou atualiza o serviço;
  - guarda o binário anterior e espera o `/health` com `"database":true` por 30 s;
  - sem saúde: volta o binário anterior e mostra o fim do log.
- `scripts/deploy-pc.ps1`, no PC de desenvolvimento: compila em release, copia o `.exe` e o
  `deploy/windows/` para o PC (pelo caminho da decisão 7) e chama o `instalar.ps1`.
- Teste local: `scripts/teste-servico-windows.ps1`, que instala o serviço num Postgres local com uma
  porta de teste, mata o processo e confere que ele volta, e para o serviço conferindo o log de
  "encerrando" (parada limpa).
- Scripts em UTF-8 com BOM.

## Como conferir

- Reiniciar o PC sem logar: `curl http://127.0.0.1:3000/health` responde `"database":true`.
- Um deploy com um binário quebrado volta sozinho para o anterior.
- O `.env` não é legível por um usuário comum (`icacls`).
