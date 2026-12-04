# Postgres no PC

Status: ready-for-human
Tipo: documentação no git (`deploy/windows/LEIA.md`) e execução pelo dono no PC
Blocked by: nenhuma

## O que fazer

- Escrever em `deploy/windows/LEIA.md` o passo a passo:
  - descobrir a versão do Neon (`SHOW server_version`) e instalar o PostgreSQL da mesma versão
    principal ou maior, pelo instalador oficial, como serviço automático;
  - `listen_addresses = 'localhost'` no `postgresql.conf` e reiniciar o serviço;
  - apagar a regra de entrada da 5432 no firewall, se o instalador criar;
  - criar o papel `call` (sem superusuário) e o banco `call`, dono `call`;
  - a senha só no `.env` do serviço (issue 04), escolhida pelo dono.
- O dono executa no PC.

## Como conferir

- `Test-NetConnection <ip do PC na rede> -Port 5432`, de outra máquina, falha.
- `psql -h localhost -U call -d call -c 'select 1'` funciona no PC.
- Depois de reiniciar o PC, o serviço do Postgres está rodando sem login.

## Comments

### Escrito

- `deploy/windows/LEIA.md`, seções 1 (o Windows: energia, volta da energia, Windows Update, perfil
  de rede) e 2 (o Postgres: versão, instalação, `listen_addresses`, firewall, papel e banco).
- A versão vem do painel do Neon. Sem extensões nas migrations, então o papel `call` não precisa
  de superusuário.
- `scripts\conferir-postgres-pc.ps1`, rodado no servidor como administrador. Só lê e confere o
  serviço, a escuta só no loopback, o firewall, o login, o `rolsuper` e o encoding.
- Testado nesta máquina, sem Postgres instalado: só a falha clara e a exigência de administrador.
  O caminho de sucesso é conferido pelo dono no servidor.
- O perfil de rede "Pública" basta; a spec e a issue 05 diziam "Privada" e foram corrigidas.
- Sem versão nova: nada muda no app nem no servidor.
