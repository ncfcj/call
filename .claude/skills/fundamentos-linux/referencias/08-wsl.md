# 8. WSL2 por dentro

Leia para: entender o que é o servidor WSL, por que ele desliga, o que cada configuração faz, como
manter e atualizar. A rede tem capítulo próprio (9) e o relógio também (10).

Versões vistas em 23/12/2026: linha 2.7 (kernel 6.6), 3.0.x estável (kernel 6.18) e 3.1.0 em prévia. Isso
muda rápido: confira `wsl --version` antes de aplicar um detalhe daqui.

## 8.1 O que é

O WSL**2** roda um núcleo Linux de verdade numa máquina virtual leve. O WSL**1** traduzia chamadas de
sistema para o Windows, sem núcleo Linux; não serve para Docker. `wsl -l -v` mostra a versão de cada
distro.

**Uma VM só para todas as distros.** Elas dividem núcleo, memória, rede e relógio. Cada uma tem os
próprios processos, montagens e nome. `wsl --shutdown` derruba **todas**.

```
Windows
  wsl.exe ──COM──> wslservice.exe (serviço, roda como SYSTEM)
                        │ pede uma VM ao Hyper-V (HCS)
────────────────────────┼───────────────────────────────  hvsocket (não usa a rede)
VM Linux                ▼
  núcleo da Microsoft → mini_init (PID 1 da VM)
                          ├─ gns          configura rede e DNS
                          ├─ chronyd      acerta o relógio com o Windows
                          └─ por distro, em namespaces próprios:
                                init → systemd → seus serviços, Docker
                                 └─ relay ↔ seu terminal
```

[Microsoft: WSL technical documentation; código: src/linux/init]

O que tirar daí:

- **O terminal não passa pela rede.** Ele usa *hvsocket*, um canal direto entre a VM e o Windows. Se a
  rede do WSL morrer, `wsl.exe` ainda entra. É o seu acesso de emergência.
- **O núcleo é da Microsoft**, em `C:\Program Files\WSL`. O `apt upgrade` não o troca. Módulos e opções
  são os que ela compilou.
- Com `systemd=true`, o systemd é o PID 1 **da distro**, não da VM. O `init` do WSL espera o systemd
  ficar pronto por um tempo limitado (10 s por padrão).

## 8.2 Ciclo de vida: por que ele desliga sozinho

Este é o ponto que mais derruba servidor em WSL. São **dois** relógios de ociosidade:

| O que desliga | Quando | Ajuste | Padrão |
|---|---|---|---|
| A **distro** (instância) | Sem processo ligado a uma sessão do Windows | `[general] instanceIdleTimeout` | 15 s |
| A **VM** | Sem nenhuma distro ativa | `[wsl2] vmIdleTimeout` | 60 s |

`-1` desliga a espera. A documentação só diz isso com todas as letras para o `instanceIdleTimeout`; para o
`vmIdleTimeout` é o uso comum, então confirme no seu servidor. [Microsoft: wsl-config]

**Serviços do systemd não contam como atividade.** Docker rodando não segura a distro no ar. O que
segura é um processo vivo iniciado por `wsl.exe`. [Microsoft: systemd] Por isso o arranjo de servidor
precisa de:

1. Uma tarefa agendada **na inicialização do Windows** que roda algo sem fim, como
   `wsl.exe -d DISTRO --exec sleep infinity`.
2. `vmIdleTimeout=-1` e, nas versões que o têm, `instanceIdleTimeout=-1`, como segunda proteção.
3. A tarefa configurada para não ser encerrada por tempo (o padrão do Agendador é 3 dias) e para
   recomeçar se falhar.
4. Energia: sem suspensão, sem hibernação, tampa sem ação. VM não roda com o PC dormindo.

A tarefa "rodar com o usuário conectado ou não" trabalha na sessão 0, e há relatos de que o WSL da Loja
falha ali. [relato: microsoft/WSL #9231] Em outras máquinas funciona. **Só há uma prova que vale:
reiniciar o Windows, não entrar na conta, e testar o serviço de outro aparelho.**

As distros são **por usuário do Windows**. Uma tarefa que roda como `SYSTEM` não vê a distro da sua
conta.

## 8.3 Os dois arquivos de configuração

| | `%UserProfile%\.wslconfig` | `/etc/wsl.conf` |
|---|---|---|
| Vale para | A VM, todas as distros | Uma distro |
| Trata de | Memória, CPU, rede, núcleo | systemd, montagem do Windows, usuário, interop |
| Passa a valer | Depois de `wsl --shutdown` | Depois de `wsl --terminate DISTRO` |

Base para servidor, a adaptar:

```ini
# .wslconfig
[wsl2]
memory=8GB
swap=4GB
networkingMode=mirrored
vmIdleTimeout=-1

[general]
instanceIdleTimeout=-1
```

```ini
# /etc/wsl.conf
[boot]
systemd=true

[interop]
appendWindowsPath=false
```

- Arquivo mal escrito **não para nada**: o WSL sobe sem as configurações, e um erro numa linha pode levar
  junto as outras, como o modo de rede. Confira o efeito
  (`free -m`, `nproc`, `ip a`), não o arquivo. Salvar o `.wslconfig` como `.wslconfig.txt` é um
  clássico.
- `kernelCommandLine` e `kernel` próprios funcionam, mas você passa a ser o dono da manutenção.
- `defaultVhdSize` (1 TB) é o tamanho máximo, não o ocupado.
- `safeMode=true` sobe o WSL com recursos desligados, para consertar uma configuração ruim.

## 8.4 Arquivos entre os dois lados

- **Linux vê o Windows** em `/mnt/c`, pelo protocolo Plan 9 sobre a VM. Cada operação atravessa a
  fronteira: lento para muitos arquivos pequenos (capítulo 3).
- **Windows vê o Linux** em `\\wsl.localhost\DISTRO`. Abrir isso **liga** a distro.
- Nunca mexa nos arquivos do Linux por dentro da pasta `AppData` do Windows. E nunca exponha dado de
  banco por nenhuma das duas pontes.
- Permissão em `/mnt/c` só existe de verdade com `metadata` ligado. Sem isso, `chmod 600` numa chave SSH
  não tem efeito, e o `ssh` a recusa.
- Fim de linha: um script salvo no Windows com CRLF falha com `/bin/bash^M` ou `203/EXEC`.

## 8.5 Programas entre os dois lados

O Linux executa `.exe` porque o `binfmt_misc` reconhece o formato e entrega ao `init` do WSL, que pede ao
Windows. `WSLENV` lista variáveis que atravessam, e converte caminhos (`/p`). Num servidor isso costuma
ser mais risco do que utilidade: capítulo 7.6.

## 8.6 Manutenção

| Tarefa | Comando | Cuidado |
|---|---|---|
| Ver versões | `wsl --version`, `wsl -l -v`, `uname -r` | Anote antes de atualizar |
| Atualizar WSL e núcleo | `wsl --update` | Pede `--shutdown`; faça em janela |
| Reiniciar tudo | `wsl --shutdown` | Derruba tudo. Siga o roteiro abaixo |
| Cópia inteira | `wsl --export DISTRO arq.tar` | Com a distro parada; não troca o `pg_dump` |
| Mudar de disco | `wsl --manage DISTRO --move PASTA` | Faça cópia antes |
| Aumentar o disco | `wsl --manage DISTRO --resize 512GB` | WSL 2.5+, depois de `wsl --shutdown` |

**`wsl --unregister` apaga a distro com todos os dados, sem lixeira.** Nunca o sugira como conserto.

**Reinício limpo do WSL.** O `--shutdown` não espera o seu banco terminar. O PostgreSQL se recupera de uma
queda, mas parar antes evita testar isso toda semana:

1. Faça e confira um backup, copie o `.wslconfig` e anote o estado (`free -m`, modo de rede). Pause o que mexe
   no Docker sozinho: timers de deploy e runners de CI. Fique no Windows, porque o SSH cai.
2. No Linux: `docker compose stop`, com os mesmos perfis e variáveis com que o serviço subiu.
3. No Windows: `wsl --shutdown`, esperar `wsl --list --running` ficar vazio, e depois religar o que segura a distro
   (`Start-ScheduledTask -TaskName 'NOME DA TAREFA'`).
4. No Linux: `docker compose start` (religa os mesmos contêineres) ou `up -d` (recria o que mudou). **Não pule:** com `unless-stopped`, o que foi parado à mão não volta
   sozinho.
5. Conferir se a configuração valeu, se timers e runners voltaram, e testar o serviço de outro aparelho.
   Deu errado: volte a cópia do `.wslconfig` e repita.

O **Windows Update reinicia** a máquina. Ajuste o horário ativo, e garanta que o servidor volta sozinho.

## 8.7 O que o WSL não oferece

- Não é um produto de servidor. A Microsoft diz que produção é possível, mas que ele foi projetado para o
  dia a dia de desenvolvimento, e indica para produção a API de contêineres do WSL, da série 3.
  [Microsoft: FAQ] Entre as diferenças que ela lista: a VM liga e desliga sozinha, e o núcleo é atualizado
  automaticamente.
- Núcleo sem *Livepatch*, sem escolha de versão estável, com AppArmor inativo por padrão.
- Um andar a mais em tudo: relógio, rede, disco e energia dependem também do Windows.
- Reinício em duas camadas: Windows e WSL, com causas diferentes.

Nada disso impede um servidor pequeno. Mas cada item precisa de uma resposta. O capítulo 12 ajuda a
decidir entre ficar, trocar por VM do Hyper-V ou instalar Linux direto.

## 8.8 Quando o WSL não responde

1. `wsl -l -v`: a distro está `Running` ou `Stopped`?
2. `wsl -d DISTRO -- uptime`: entra? Então o núcleo vive e o problema é rede ou serviço.
3. Entrou: `systemctl --failed`, `journalctl -b -p err`, `dmesg | tail`.
4. Não entra: Visualizador de Eventos do Windows, `Get-Service wslservice`, espaço livre no disco do
   Windows (sem espaço o VHDX para de crescer, e o Linux passa a ver erro de E/S).
5. `wsl --shutdown` e subir de novo, **depois** de guardar as provas.
6. Persistiu: `safeMode=true`, e só então pensar em versão (`wsl --update`).

## 8.9 Conferência rápida

- [ ] O servidor volta depois de reiniciar o Windows **sem login**?
- [ ] As duas ociosidades estão desligadas, e há um processo segurando a distro?
- [ ] Os dados vivem no disco do Linux, e o backup fora dele?
- [ ] Sei a versão do WSL e do núcleo de hoje?
- [ ] O disco do Windows tem folga e aviso?
