# WSL e Docker no PC, subindo sem login

Status: resolved
Tipo: documentação no git (`deploy/wsl/LEIA.md`), script de conferência e execução pelo dono no PC
Blocked by: nenhuma

## O que fazer

- Escrever em `deploy/wsl/LEIA.md` o passo a passo:
  - o Windows: energia, volta da energia na BIOS, horário ativo do Windows Update, perfil de rede;
  - `wsl --install -d Ubuntu-24.04`, com o usuário do Ubuntu criado pelo dono;
  - `systemd=true` no `/etc/wsl.conf`;
  - o Docker Engine pelo repositório oficial da Docker (não o Docker Desktop) e o usuário no grupo
    `docker`;
  - o `%UserProfile%\.wslconfig` com `vmIdleTimeout=-1` e o teto de memória;
  - a tarefa do Agendador que liga e segura a distro ao iniciar o Windows, sem login, com a senha do
    Windows digitada pelo dono no próprio Agendador.
- `scripts/conferir-wsl-pc.ps1`, rodado no Windows do PC, que só lê e confere:
  - a tarefa registrada, ligada e com o gatilho "ao iniciar";
  - a distro rodando, em WSL 2;
  - o systemd como PID 1 e o `docker` ativo;
  - o `.wslconfig` com `vmIdleTimeout=-1`;
  - o modo de rede do WSL não é o "mirrored".

## Como conferir

- Reiniciar o PC **sem fazer login** e, de outra máquina, esperar alguns minutos; depois, fazer
  login e rodar o script: a distro já estava rodando antes do login (o `uptime` do Ubuntu é
  anterior ao login).
- `docker run --rm hello-world` funciona no Ubuntu sem `sudo`.

## Comments

### Escrito

- `deploy/wsl/LEIA.md`, seções 1 (o Windows) e 2 (Ubuntu 24.04 no WSL2, systemd, Docker Engine
  pelo repositório oficial, `.wslconfig` e a tarefa "Call - WSL" do Agendador).
- `scripts\conferir-wsl-pc.ps1`, que só lê. Testado nesta máquina, contra a distro `Ubuntu`: os
  passos de distro, systemd e `docker` sem `sudo` passam, e ele acusa o que falta aqui (sem
  tarefa, Docker Desktop em vez do Engine, sem `.wslconfig`).
- Falta o dono rodar no servidor, com o reinício sem login.
- Sem versão nova: nada muda no app nem no servidor.

### Decisões do dono (05/12/2026)

- O dono confirmou que o WSL e o Docker estão prontos no PC servidor.
