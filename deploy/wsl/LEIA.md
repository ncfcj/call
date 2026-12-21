# O Call num PC com Windows 11, em Docker no WSL

Guia de instalação do servidor em casa. A spec é `.scratch/servidor-em-casa/spec.md`. Cada seção
corresponde a uma issue e é completada no PR dela.

Regras para o guia todo:

- **PowerShell (Admin)** quer dizer o Terminal como administrador, no Windows do PC servidor (botão
  direito no Iniciar → "Terminal (Admin)"). **Ubuntu** quer dizer o terminal do Ubuntu do WSL.
- **Senhas, chaves e tokens nunca vão para o git, para o chat nem para arquivos fora do lugar
  indicado.** Guarde cada um num gerenciador de senhas assim que for criado.
- **Não instale o Docker Desktop** neste PC: ele só sobe depois do login. Se já estiver instalado,
  desinstale antes, ou desligue a integração dele com o WSL.
- **Nunca rode `wsl --unregister`** na distro do Call: o banco mora no disco virtual dela.

## 1. O Windows

Para o PC ficar sempre no ar e voltar sozinho depois de uma queda.

1. **Energia:** sem suspensão, sem hibernação e sem desligar o disco, na tomada. No PowerShell
   (Admin):

   ```powershell
   powercfg /change standby-timeout-ac 0
   powercfg /change hibernate-timeout-ac 0
   powercfg /change disk-timeout-ac 0
   powercfg /hibernate off
   ```

2. **Volta da energia:** na BIOS/UEFI, a opção que liga o PC quando a energia volta. O nome varia
   com o fabricante: "Restore on AC Power Loss", "AC Back" ou "Power On after Power Fail". Escolha
   "Power On".
3. **Windows Update:** em Configurações → Windows Update → Opções avançadas → Horário ativo, cubra
   o horário em que vocês usam o Call. O reinício das atualizações cai fora dele.
4. **Perfil da rede:** `Get-NetConnectionProfile` deve mostrar "Public", o mais fechado. O túnel
   não precisa de nenhuma entrada.

## 2. O WSL e o Docker (issue 03)

### 2.1 Instalar o Ubuntu

No PowerShell (Admin):

```powershell
wsl --install -d Ubuntu-24.04
```

Reinicie se ele pedir. Na primeira abertura, o Ubuntu pede um usuário e uma senha: são só do
Ubuntu, e a senha vai para o gerenciador de senhas. Depois confira:

```powershell
wsl --update
wsl -l -v
```

O `Ubuntu-24.04` precisa aparecer com `VERSION 2`.

### 2.2 Ligar o systemd

No Ubuntu:

```bash
printf '[boot]\nsystemd=true\n' | sudo tee /etc/wsl.conf
```

No PowerShell, `wsl --shutdown`. Abra o Ubuntu de novo e confira: `ps -p 1 -o comm=` precisa
mostrar `systemd`.

### 2.3 Instalar o Docker Engine

No Ubuntu, pelo repositório oficial da Docker:

```bash
sudo apt-get update
sudo apt-get install -y ca-certificates curl
sudo install -m 0755 -d /etc/apt/keyrings
sudo curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
sudo chmod a+r /etc/apt/keyrings/docker.asc
echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] https://download.docker.com/linux/ubuntu $(. /etc/os-release && echo "$VERSION_CODENAME") stable" |
    sudo tee /etc/apt/sources.list.d/docker.list >/dev/null
sudo apt-get update
sudo apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
sudo systemctl enable --now docker containerd
sudo usermod -aG docker "$USER"
```

Feche e abra o Ubuntu (o grupo `docker` vale a partir da próxima sessão) e confira:

```bash
docker run --rm hello-world
```

### 2.4 O WSL ligado e com memória limitada

Crie (ou edite) o arquivo `%UserProfile%\.wslconfig` no Windows, com o Bloco de Notas:

```ini
[wsl2]
# Teto de memória da VM do WSL. 4 GB bastam para o banco e o Call; com o Elastic no PC, mais.
memory=4GB
# Não desligar a VM por ociosidade.
vmIdleTimeout=-1
```

Não acrescente `networkingMode=mirrored` agora: ele só entra com o LiveKit no PC (seção 6). No
modo padrão, o que escuta no `127.0.0.1` do WSL não aparece na rede de casa. Aplique com
`wsl --shutdown`.

### 2.5 Ligar o WSL ao iniciar o Windows, sem login

Uma tarefa do Agendador liga a distro quando o Windows inicia e a mantém ligada. O systemd sobe o
Docker, e o Docker sobe os contêineres. No PowerShell (Admin), **logado com a conta que instalou o
Ubuntu**:

```powershell
$acao = New-ScheduledTaskAction -Execute "wsl.exe" -Argument "-d Ubuntu-24.04 --exec sleep infinity"
$gatilho = New-ScheduledTaskTrigger -AtStartup
$config = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) `
    -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1) `
    -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
$cred = Get-Credential -UserName "$env:USERDOMAIN\$env:USERNAME" -Message "Senha do Windows para a tarefa do WSL"
Register-ScheduledTask -TaskName "Call - WSL" -Action $acao -Trigger $gatilho -Settings $config `
    -User $cred.UserName -Password $cred.GetNetworkCredential().Password -RunLevel Limited
Start-ScheduledTask -TaskName "Call - WSL"
```

- A janela pede a **senha do Windows** da sua conta (com conta Microsoft, a senha dela, não o PIN).
  Ela fica guardada pelo Agendador, que precisa dela para rodar sem ninguém logado. Ela só passa
  pelo seu terminal.
- Se você trocar a senha do Windows, registre a tarefa de novo.

### 2.6 Conferir

No PowerShell (não precisa ser Admin), com o repositório baixado no Windows (`git clone` ou o ZIP
do GitHub, por exemplo em `C:\Call-repo`):

```powershell
powershell -ExecutionPolicy Bypass -File C:\Call-repo\scripts\conferir-wsl-pc.ps1
```

Ele só lê e confere:

- a tarefa "Call - WSL" ligada, ao iniciar, com senha guardada;
- a distro rodando em WSL 2;
- o systemd como PID 1 e o Docker ativo;
- o `docker` sem `sudo`;
- o `.wslconfig` com `vmIdleTimeout=-1` e sem o modo "mirrored".

**O teste que importa:**

1. Reinicie o PC e **não faça login**.
2. Espere uns 5 minutos.
3. Faça login e rode no Ubuntu `uptime -s`.

A hora mostrada precisa ser **anterior** ao seu login: o WSL subiu sozinho. Rode o script de novo.

## 3. O Call no ar: o banco e a API (issue 04)

O `deploy/wsl/compose.yaml` sobe dois contêineres:

- `db`: o Postgres 17, sem nenhuma porta aberta. Os dados ficam no volume `call_pgdata`, dentro do
  disco virtual do WSL;
- `server`: o call-server, compilado aqui mesmo a partir do `deploy/Dockerfile`. Ele responde só no
  `127.0.0.1:3000` do Ubuntu, que a rede de casa não alcança. O túnel (issue 05) é que vai levá-lo à
  internet.

Os dois voltam sozinhos depois de um reinício (`restart: unless-stopped`), e os logs giram em 10
arquivos de 10 MB.

### 3.1 Instalar

Um comando no Ubuntu baixa o repositório e instala (troque o endereço pelo do Call):

```bash
git clone https://github.com/ncfcj/call.git ~/call && ~/call/deploy/wsl/instalar.sh callserver.com.br
```

Sem o domínio comprado ainda, use o nome planejado: ele vai para o `WEB_ORIGIN` e pode ser corrigido
depois no `~/call-env/call.env`. Sem o endereço no comando, o script pergunta.

Na primeira vez, ele cria a pasta `~/call-env`, só sua, com dois arquivos:

- `db.env`: as senhas do banco, geradas na hora;
- `call.env`: a configuração do Call, com o `JWT_SECRET` gerado e a senha do banco já na
  `DATABASE_URL`.

Depois ele pergunta o que falta. Os valores secretos não aparecem enquanto você digita:

- a URL, a chave e o segredo do LiveKit: os mesmos do Render (painel do Render → o serviço →
  Environment) ou novos do painel do LiveKit Cloud (Settings → Keys);
- o `SIGNUP_CODE`, o código para criar conta: digite o do Render, ou só aperte `Enter` para gerar
  um novo, que aparece uma vez na tela.

Então ele compila a imagem (a primeira vez leva de 10 a 30 minutos), sobe os dois contêineres e
espera o `/health`. No fim precisa aparecer "No ar".

**Guarde no gerenciador de senhas** o conteúdo do `~/call-env/db.env` e do `~/call-env/call.env`
(`cat ~/call-env/db.env ~/call-env/call.env` mostra os dois). Sem eles, um backup do banco não volta
a ser um Call.

Se parar no meio, rode o mesmo comando de novo: o que já existe fica como está.

### 3.2 Testar antes (opcional)

```bash
bash ~/call/scripts/teste-compose-producao.sh
```

Ele sobe uma cópia de teste, com outro nome, outra porta e segredos falsos, confere tudo e apaga a
cópia no fim. No fim precisa aparecer "Tudo certo". A instalação de verdade aproveita o cache da
compilação.

### 3.3 Conferir depois de reiniciar sem login

O teste que importa: reinicie o PC **sem fazer login**, espere 5 minutos, entre e rode no
**PowerShell** (não precisa ser Admin), com a cópia do repositório no Windows da seção 2.6
(atualize-a antes: `git -C C:\Call-repo pull`, ou baixe o ZIP de novo):

```powershell
powershell -ExecutionPolicy Bypass -File C:\Call-repo\scripts\conferir-call-pc.ps1
```

Ele só lê e confere:

- o WSL e o Docker (o `conferir-wsl-pc.ps1` da seção 2.6);
- os dois contêineres no ar, o `/health` com o banco ligado e o `restart: unless-stopped`;
- que o Call subiu **antes** do seu login;
- que as portas 3000 e 5432 estão fechadas no IP do PC na rede de casa;
- a pasta `~/call-env` com permissão 700 e os arquivos com 600, sem `PREENCHA`;
- o timer do backup (seção 4).

No fim precisa aparecer "Tudo certo". Confira também de outro aparelho da rede (o celular):
`http://IP-DO-PC:3000` **não pode** abrir. O script mostra o IP.

### 3.4 Ver na hora

No Ubuntu:

```bash
curl http://127.0.0.1:3000/health
cd ~/call/deploy/wsl && docker compose ps
```

### 3.5 Atualizar

Quando sair uma versão nova na `main`:

```bash
~/call/deploy/wsl/atualizar.sh
```

Ele baixa a `main`, compila, troca o `server` e espera o `/health` por 60 s. Se a versão nova não
subir, ele volta sozinho para a anterior e mostra o fim do log. O banco não volta: as migrations da
versão nova já rodaram. Por isso as versões só mudam o banco de forma compatível. Com
`--ref <commit>`, ele publica um commit da `main` (o deploy pelo GitHub, seção 3.8, usa este).

### 3.6 Comandos do dia a dia

Na pasta `~/call/deploy/wsl`:

| Para | Comando |
| --- | --- |
| Ver o estado | `docker compose ps` |
| Ver o log da API | `docker compose logs --tail 100 -f server` |
| Reiniciar a API | `docker compose restart server` |
| Parar tudo (com o túnel) | `COMPOSE_PROFILES=tunel docker compose stop` |
| Subir tudo (com o túnel) | `COMPOSE_PROFILES=tunel docker compose up -d` |

**Nunca rode `docker compose down -v`** nem `docker volume rm call_pgdata`: o `-v` apaga o volume do
banco. O `down` sem `-v` não apaga dados.

### 3.7 O túnel do Cloudflare (issue 05)

O túnel é a única entrada da internet no PC: o `cloudflared` sai do PC até o Cloudflare, e nenhuma
porta do roteador abre. O token do túnel fica num arquivo só dele, `~/call-env/tunnel.env`.

1. No painel do Cloudflare, **Zero Trust → Networks → Tunnels → Create a tunnel**, tipo
   **Cloudflared**. Na tela de instalação, não instale nada: copie só o token (o texto longo depois
   de `--token`).
2. No Ubuntu, guarde o token sem que ele apareça na tela (cole e aperte Enter):

   ```bash
   read -rs TOKEN && (umask 077 && echo "TUNNEL_TOKEN=$TOKEN" > ~/call-env/tunnel.env) && unset TOKEN
   ```

3. Suba o túnel junto com o resto. O `instalar.sh` e o `atualizar.sh` o incluem sozinhos quando o
   `tunnel.env` existe; à mão:

   ```bash
   cd ~/call/deploy/wsl && COMPOSE_PROFILES=tunel docker compose up -d cloudflared
   ```

   No painel, o túnel passa a **Healthy**. O log: `docker compose logs --tail 30 cloudflared`.
4. No painel do túnel, aba **Public Hostname → Add a public hostname**: subdomínio `teste`, domínio
   `callserver.com.br`, tipo **HTTP**, URL `server:3000`. Confira de qualquer navegador:
   `https://teste.callserver.com.br/health`.
5. **Não crie** o `callserver.com.br` sem subdomínio agora: ele entra no passo 3 da virada (issue 10).

O firewall do Windows não precisa de regra nova, e nada de `netsh portproxy`.

Para trocar o token (por exemplo, se ele vazar: no painel, o túnel → **Refresh token**), repita o
passo 2 e rode `COMPOSE_PROFILES=tunel docker compose up -d --force-recreate cloudflared`.

### 3.8 Deploy pelo GitHub

Depois de ligado, uma versão nova do servidor vai ao ar por um botão no GitHub, sem entrar no PC.

**Ligar, uma vez:**

1. No GitHub: **foto do perfil → Settings → Developer settings → Personal access tokens →
   Fine-grained tokens → Generate new token**.
   - **Repository access:** "Only select repositories" → `ncfcj/call`.
   - **Permissions → Repository permissions → Deployments:** "Read and write". Nenhuma outra.
   - Validade: a maior que aceitar (anote para trocar antes de vencer).
2. No Ubuntu (ele pede o token, sem eco, e a senha do sudo):

   ```bash
   ~/call/deploy/wsl/instalar-deploy.sh
   ```

**Publicar uma versão:**

1. Com o PR na `main` e a CI verde: **Actions → Deploy do servidor → Run workflow**. O campo
   aceita um commit da `main` (o padrão é o último).
2. Em até 1 minuto, o PC pega o pedido e roda o `atualizar.sh` naquele commit. Se a versão nova
   não subir, ele volta para a anterior, como na seção 3.5.
3. O resultado aparece em **Deployments → producao**, na página do repositório: "success" ou
   "failure". O log fica no PC: `journalctl -u call-deploy -n 100`.

O workflow só cria o pedido; quem publica é o PC, que busca no GitHub (nada entra no PC, e nenhum
pull request de fora roda aqui). O `atualizar.sh` recusa um commit que não esteja na `main`.

Para trocar o token (vencido, ou se vazar: revogue no GitHub), rode o `instalar-deploy.sh` de novo.
Para desligar: `sudo systemctl disable --now call-deploy.timer`.

### 3.9 O Portainer: ver os contêineres de outro PC da rede

Um painel web com os contêineres, os logs e o uso de CPU e memória, aberto só na rede de casa.
Com o socket do Docker, quem entra no Portainer manda no PC: senha forte, a porta só para
192.168.15.0/24 e **nunca** no túnel nem no roteador.

1. Ligar (no Ubuntu):

   ```bash
   touch ~/call-env/portainer.ligado
   cd ~/call/deploy/wsl && . ./comum.sh && docker compose up -d portainer
   ```

2. Em até 5 minutos, abra `https://localhost:9443` neste PC (o aviso de certificado é esperado),
   cole o setup token (`docker logs call-portainer-1 2>&1 | grep -i token`) e crie o admin. Passou
   do prazo: `docker restart call-portainer-1` e pegue o token novo.
3. No PowerShell como administrador, libere a 9443 só para a rede de casa. Com o WSL espelhado,
   precisa das duas regras:

   ```powershell
   New-NetFirewallRule -DisplayName "Call Portainer" -Direction Inbound -Protocol TCP -LocalPort 9443 -RemoteAddress 192.168.15.0/24 -Action Allow
   New-NetFirewallHyperVRule -Name CallPortainer -DisplayName "Call Portainer" -Direction Inbound -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol TCP -LocalPorts 9443 -RemoteAddresses 192.168.15.0/24 -Action Allow
   ```

4. Do outro PC: `https://192.168.15.10:9443`. Daqui mesmo o IP da rede pode não responder: teste
   de outra máquina.

Desligar: `rm ~/call-env/portainer.ligado && docker rm -f call-portainer-1` (os dados ficam no
volume `call_portainer`).

### 3.10 O terminal do Ubuntu de outro PC da rede (SSH)

O console do Portainer só entra nos contêineres. Para rodar comandos no Ubuntu do servidor (o
`atualizar.sh`, o `nexus.sh`, um `cat ~/call-env/...`) de outro PC, use SSH. Quem entra por ele
manda no PC, igual ao Portainer: **só chave, nunca senha**, a porta só para 192.168.15.0/24 e
**nunca** no túnel nem no roteador. A porta é a **2222**: com o WSL espelhado, a 22 brigaria com um
SSH do próprio Windows.

1. **No outro PC** (PowerShell comum), crie a chave e copie a parte pública. Dê uma senha à chave
   quando ela pedir: se alguém copiar o arquivo, sem a senha ele não serve. Se o PowerShell não
   conhecer o `ssh-keygen`, falta o Cliente OpenSSH do Windows: instale num PowerShell como
   administrador com `Add-WindowsCapability -Online -Name OpenSSH.Client~~~~0.0.1.0` e abra outro
   PowerShell.

   ```powershell
   ssh-keygen -t ed25519 -C "Nilton-Desktop"
   Get-Content $env:USERPROFILE\.ssh\id_ed25519.pub | Set-Clipboard
   ```

   A área de transferência é deste PC, não do servidor: leve a linha `.pub` até lá por e-mail ou
   chat. Ela não é segredo. A outra (`id_ed25519`)
   nunca sai deste PC.

2. **No servidor, no Ubuntu**, instale o SSH, cole a chave e feche a senha:

   ```bash
   sudo apt install -y openssh-server
   mkdir -p ~/.ssh && chmod 700 ~/.ssh
   echo 'ssh-ed25519 AAAA... Nilton-Desktop' >> ~/.ssh/authorized_keys   # a linha inteira do .pub
   chmod 600 ~/.ssh/authorized_keys
   cat ~/.ssh/authorized_keys       # só as linhas ssh-ed25519, nada perdido
   sudo tee /etc/ssh/sshd_config.d/10-call.conf >/dev/null <<EOF
   Port 2222
   PasswordAuthentication no
   KbdInteractiveAuthentication no
   PermitRootLogin no
   AllowUsers $USER
   EOF
   sudo systemctl disable --now ssh.socket && sudo systemctl enable --now ssh.service
   sudo sshd -t && sudo ss -tlnp | grep 2222
   ```

   O `sshd -t` não pode mostrar erro, e a última linha precisa mostrar o `sshd` na 2222. O
   `ssh.service` no lugar do `ssh.socket` faz a porta valer sem truque e sobe sozinho com o WSL.

3. **No servidor, no PowerShell como administrador**, libere a 2222 só para a rede de casa. Com o
   WSL espelhado, precisa das duas regras:

   ```powershell
   New-NetFirewallRule -DisplayName "Call SSH" -Direction Inbound -Protocol TCP -LocalPort 2222 -RemoteAddress 192.168.15.0/24 -Action Allow
   New-NetFirewallHyperVRule -Name CallSSH -DisplayName "Call SSH" -Direction Inbound -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol TCP -LocalPorts 2222 -RemoteAddresses 192.168.15.0/24 -Action Allow
   ```

4. **No outro PC**, dê um apelido ao servidor: o PowerShell abaixo cria o `%UserProfile%\.ssh\config`.
   Troque `USUARIO` pelo usuário do Ubuntu (`whoami` no servidor):

   ```powershell
   @"
   Host servidor
       HostName 192.168.15.10
       Port 2222
       User USUARIO
   "@ | Set-Content -Encoding ascii $env:USERPROFILE\.ssh\config
   ```

   Teste: `ssh servidor` abre o terminal do Ubuntu (na primeira vez ele pergunta se confia no
   servidor: `yes`). Um comando só, sem abrir o terminal:

   ```powershell
   ssh servidor "cat ~/call-env/nexus-imagem"
   ssh servidor "~/call/deploy/wsl/nexus.sh estado"
   ```

   Comandos com `sudo` pedem a senha do Ubuntu; para eles, `ssh -t servidor "sudo ..."`.

Conferir que a senha está fechada, do outro PC: `ssh -o PubkeyAuthentication=no servidor` precisa
responder `Permission denied (publickey)`, sem pedir senha.

Outro PC novo: repita o passo 1 nele e acrescente a linha `.pub` dele no `authorized_keys`. Tirar
um PC: apague a linha dele. Desligar tudo: `sudo systemctl disable --now ssh.service` e
`Remove-NetFirewallRule -DisplayName "Call SSH"; Remove-NetFirewallHyperVRule -Name CallSSH`.

## 4. O backup do banco (issue 06)

O banco mora no disco virtual do WSL: reinstalar a distro o apaga. Por isso, todo dia de madrugada,
o `deploy/wsl/backup.sh` faz um `pg_dump` para uma pasta num disco do Windows. Ele guarda os 7
backups mais novos e, antes deles, um por semana de mais 4 semanas: cerca de um mês de história.

### 4.1 Escolher a pasta

A pasta fica num disco do Windows, que no Ubuntu aparece como `/mnt/<letra>`: `D:\call-backups` é
`/mnt/d/call-backups`. Um segundo disco é o melhor. Com só o `C:`, use `/mnt/c/call-backups`: ele
protege de uma reinstalação do WSL, mas não de o disco morrer (para isso, a cópia fora de casa, em
4.5).

O dump tem as mensagens e os hashes das senhas. Não use uma pasta compartilhada na rede nem uma
pasta que o OneDrive sincroniza sem cifra.

### 4.2 Ligar

No Ubuntu (troque a pasta, se for outra):

```bash
~/call/deploy/wsl/instalar-backup.sh /mnt/d/call-backups
```

Ele pede a senha do `sudo`, cria a pasta, o `~/call-env/backup.env` e o timer `call-backup`, e faz o
primeiro backup na hora. No fim precisa aparecer "Backup ligado" e a hora do próximo.

O timer usa o fuso do Ubuntu, que o WSL copia do Windows. Confira com `timedatectl`. Se o PC estiver
desligado às 4h, o backup roda assim que o WSL subir.

### 4.3 Conferir

```bash
systemctl list-timers call-backup.timer
journalctl -u call-backup -n 20
ls -l /mnt/d/call-backups
```

O `journalctl` mostra uma linha "backup concluído" por dia. Para fazer um backup fora de hora:
`sudo systemctl start call-backup`.

### 4.4 Testar a restauração, uma vez por mês

Um backup que nunca foi restaurado não é garantia. Uma vez por mês, e depois de mexer no script:

```bash
~/call/deploy/wsl/backup.sh --restaurar /mnt/d/call-backups/call-AAAA-MM-DD.dump
```

Ele restaura o arquivo num banco à parte, `call_teste`, sem tocar no `call`, mostra as contagens de
cada tabela nos dois e apaga o `call_teste`. As tabelas que mudaram depois do backup (mensagens
novas, sessões) podem diferir; uma tabela vazia no `call_teste` com dados no `call` é problema.

### 4.5 A cópia fora de casa

Um incêndio ou um roubo levam o PC e o disco juntos. Copie de vez em quando o backup mais novo para
fora de casa (a decisão 6 da spec: para onde, e quem guarda a senha). Para a nuvem, **sempre
cifrado**, por exemplo com o 7-Zip no Windows: botão direito no arquivo → 7-Zip → Adicionar ao
arquivo → formato `7z`, uma senha forte em "Criptografia" (AES-256) e "Criptografar nomes de
arquivo" marcado. A senha fica no gerenciador de senhas, junto com o `db.env` e o `call.env`: sem
eles, o backup não volta a ser um Call.

### 4.6 Voltar um backup no Call de verdade

Só num desastre (o banco perdido ou estragado). Com o Call parado, num banco vazio:

```bash
cd ~/call/deploy/wsl
docker compose stop server
docker compose exec -T db psql -U postgres -c 'DROP DATABASE call' -c 'CREATE DATABASE call OWNER call'
docker compose exec -T db pg_restore -U postgres -d call --no-owner --role=call --exit-on-error < /mnt/d/call-backups/call-AAAA-MM-DD.dump
docker compose start server
```

O `DROP DATABASE` apaga o banco atual: antes, faça um backup dele também
(`sudo systemctl start call-backup`), mesmo estragado.

## 5. A migração do Neon (issue 09)

O `deploy/wsl/migrar-banco.sh` copia o banco do Neon para o banco do PC e confere a cópia:

- faz o `pg_dump` do Neon num contêiner `postgres:17` descartável (nada a instalar), para a pasta
  dos backups (`migracao-ida-<data>.dump`);
- restaura no banco do PC com o papel `call` como dono;
- compara a contagem de cada tabela e a migration mais recente nos dois lados, e sai com erro se
  algo diferir;
- mostra o tempo de cada passo, que dimensiona a janela da virada (issue 10).

A URL do Neon tem a senha do banco. Ela nunca vai num argumento nem num arquivo: o script a lê de
uma variável que você digita sem aparecer na tela.

### 5.1 Antes

- **A mesma versão nos dois lados.** O Call do PC precisa estar na mesma versão do Render: rode o
  `~/call/deploy/wsl/atualizar.sh` depois do último deploy do Render. Com versões diferentes, a
  migration mais recente difere e o script acusa.
- **O Postgres do PC não pode ser mais velho que o do Neon.** No painel do Neon, o projeto mostra
  a versão. O PC usa a 17.
- **A URL direta do Neon:** painel do Neon → o projeto → **Connect** → desligue **Connection
  pooling** e copie a URL. O endereço sem `-pooler` é o certo para o `pg_dump`.
- **A pasta dos backups existe** (seção 4). Sem o backup ligado, crie uma: `mkdir -p /mnt/d/call-backups`.

### 5.2 O ensaio, com o Render no ar

O ensaio copia o Neon para um banco à parte, `call_ensaio`, sem parar nada. No Ubuntu:

```bash
read -rs ORIGEM_URL && export ORIGEM_URL
~/call/deploy/wsl/migrar-banco.sh --banco call_ensaio
```

Cole a URL e aperte `Enter` (ela não aparece). No fim precisa aparecer "Migração concluída". Anote
na issue 10 o tempo de cada passo. Escritas no Render durante a cópia podem gerar diferença de
poucas linhas nas mensagens; para conferir de novo, sem copiar, acrescente `--so-comparar`.

Para entrar no Call com a sua conta sobre a cópia, suba um call-server de ensaio ao lado do de
verdade, ligado ao `call_ensaio`:

```bash
cd ~/call/deploy/wsl
export DATABASE_URL=$(sed -n 's|^DATABASE_URL=\(.*\)/call$|\1/call_ensaio|p' ~/call-env/call.env)
docker run -d --name call-ensaio --network call_default --env-file ~/call-env/call.env \
    -e DATABASE_URL -e BIND_ADDR=0.0.0.0:3000 -p 127.0.0.1:3001:3000 call-server:atual
unset DATABASE_URL
curl http://127.0.0.1:3001/health
```

O `/health` responde `"database":true`. Com o túnel (issue 05), um hostname `teste.callserver.com.br`
apontado para `http://call-ensaio:3000` leva o app até ele: faça login com a sua conta e confira
servidores, canais e mensagens. Sem o túnel ainda, o `/health` já mostra que a cópia sobe.

Quando terminar:

```bash
docker rm -f call-ensaio
cd ~/call/deploy/wsl && docker compose exec -T db psql -U postgres -c 'DROP DATABASE call_ensaio'
unset ORIGEM_URL
```

### 5.3 Na virada

O roteiro completo é o da issue 10. A parte do banco é: com o Render congelado, parar o `server`,
copiar por cima do banco `call` (que o call-server criou vazio na instalação) e subir de novo:

```bash
cd ~/call/deploy/wsl
docker compose stop server
read -rs ORIGEM_URL && export ORIGEM_URL
./migrar-banco.sh --substituir
docker compose start server
```

Sem o `--substituir`, o script recusa um banco que já tenha tabelas. Com o `server` no ar, recusa
mexer no banco `call`.

### 5.4 A volta para o Neon (o rollback)

Se o PC não der certo depois de já ter recebido escritas: congele o PC
(`docker compose stop server`), crie um **branch novo** no Neon (painel → Branches → New branch), e
copie o PC para ele:

```bash
read -rs DESTINO_URL && export DESTINO_URL
~/call/deploy/wsl/migrar-banco.sh --volta
```

O destino precisa estar vazio: o script recusa um banco com tabelas e não aceita `--substituir` na
volta. Depois, aponte o Render para o branch novo.

Os arquivos `migracao-*.dump` ficam na pasta dos backups, e o `backup.sh` não os apaga. Eles têm
tudo do banco: apague-os quando o prazo da virada terminar.

## 6. O LiveKit no PC (issue 12)

A voz do Call roda no próprio PC, no compose: sem o LiveKit Cloud e sem limite de minutos. O server
entrega o endereço do LiveKit (`wss://livekit.callserver.com.br`) aos apps quando alguém entra na
voz, então mudar algo aqui não pede release.

O túnel do Cloudflare só leva a sinalização (o WebSocket). O áudio vai direto ao PC, em UDP, então
esta parte depende da rede de casa e expõe o IP de casa a quem entra na voz.

### 6.1 A rede de casa

1. **IP público de verdade.** No roteador (`192.168.15.1`), veja o IP da WAN/Internet. Ele precisa
   ser igual ao que `https://1.1.1.1/cdn-cgi/trace` mostra em `ip=`. Se começar com `100.64` a
   `100.127`, ou for diferente, é CGNAT: peça IP público à operadora.
2. **IP fixo do PC na rede de casa:** reserve no DHCP do roteador o IP do PC (`192.168.15.10`),
   para o encaminhamento não se perder.
3. **Encaminhar no roteador** para o IP do PC: **7882/UDP** (o áudio) e **7881/TCP** (a reserva
   para quem não sai por UDP). Nenhuma outra porta.
4. **O WSL na rede do Windows.** No modo padrão, o Windows não repassa UDP para dentro do WSL. No
   `%UserProfile%\.wslconfig`, na seção `[wsl2]`, acrescente `networkingMode=mirrored` e aplique
   com `wsl --shutdown`. O que escuta no `127.0.0.1` continua fora da rede de casa (o
   `conferir-call-pc.ps1` confere as portas 3000 e 5432). Com o WSL espelhado, o Windows tem
   **dois** firewalls na frente do WSL: o de sempre e o do Hyper-V, que bloqueia tudo que chega por
   padrão. Libere as duas portas nos dois, no **PowerShell (Admin)**:

   ```powershell
   New-NetFirewallRule -DisplayName "Call LiveKit UDP" -Direction Inbound -Protocol UDP -LocalPort 7882 -Action Allow
   New-NetFirewallRule -DisplayName "Call LiveKit TCP" -Direction Inbound -Protocol TCP -LocalPort 7881 -Action Allow
   New-NetFirewallHyperVRule -Name CallLiveKitUDP -DisplayName "Call LiveKit UDP" -Direction Inbound -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol UDP -LocalPorts 7882 -Action Allow
   New-NetFirewallHyperVRule -Name CallLiveKitTCP -DisplayName "Call LiveKit TCP" -Direction Inbound -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol TCP -LocalPorts 7881 -Action Allow
   ```

5. **Cabo de rede**, se der: o PC serve o áudio de todos, e o Wi-Fi oscila mais.

### 6.2 O nome no túnel

No painel do túnel, um nome público `livekit.callserver.com.br` para `http://livekit:7880`.

### 6.3 Ligar

```bash
~/call/deploy/wsl/livekit.sh ligar
```

Ele gera as chaves do LiveKit na primeira vez (`~/call-env/livekit.env`), aponta o `call.env` para
`wss://livekit.callserver.com.br`, sobe o LiveKit e o painel (6.6) e recria o server. Quem estiver
na voz naquela hora cai e entra de novo. Rodar de novo não troca as chaves. Depois disso, o
`atualizar.sh` e o deploy pelo GitHub sobem o LiveKit junto (o `comum.sh` liga o perfil quando o
`livekit.env` existe).

O webhook vai direto do LiveKit ao server, pela rede do compose: nada a configurar em painel.

Confira com alguém **de fora de casa** (outra rede, ou o celular no 4G com o client web): entrar
na voz, falar e ouvir. De dentro de casa, a voz depende de o roteador aceitar o próprio IP público
(NAT loopback); se só quem está fora funcionar, veja a issue 12.

### 6.4 Ver o que está acontecendo

```bash
~/call/deploy/wsl/livekit.sh estado   # qual LiveKit o server usa e os contêineres
~/call/deploy/wsl/livekit.sh salas    # as salas de voz abertas agora e quem está em cada uma
docker compose -p call logs -f livekit
```

Quando o `livekit.yaml` muda (por exemplo, o controle de congestionamento desligado da 0.23.3), o
`atualizar.sh` e o deploy pelo GitHub recriam o LiveKit sozinhos depois do server. Quem estiver
na voz cai e o app entra de novo. À mão, se precisar:

```bash
cd ~/call/deploy/wsl && docker compose -p call up -d --force-recreate livekit
```

### 6.5 Testar antes (opcional)

```bash
bash ~/call/scripts/teste-livekit.sh
```

Sobe um Call de teste à parte, liga o LiveKit, confere o webhook chegando ao server, o painel e o
`salas`. Não testa o áudio vindo da internet: isso é o roteador.

### 6.6 O painel da voz (Grafana)

Abra **`http://localhost:3001`** neste PC (de outro PC da casa, veja abaixo). Abre direto no
painel **Call — voz (LiveKit)**: salas abertas, pessoas na voz, faixas, tráfego de mídia (a saída
pesa na banda de subida de casa), perda de pacotes, nota de qualidade das conexões, CPU e memória do
LiveKit. Atualiza a cada 10 s e guarda 30 dias.

- O Prometheus lê as métricas do LiveKit a cada 15 s e não sai da rede do compose.
- Sem login e só para ver (sem editar nem o Explore). Não há conta de admin para entrar.
  `CALL_GRAFANA_PORTA` troca a porta.
- O painel vem do git (`deploy/wsl/painel/grafana/dashboards/livekit.json`): para mudar, edite o
  JSON e suba de novo.
- O painel mostra números. Os nomes das salas e de quem está nelas estão no `livekit.sh salas` (6.4).

**De outro PC da casa:** `http://192.168.15.10:3001`. Antes, no **PowerShell (Admin)**, libere a
3001 só para a rede de casa, nos dois firewalls (o do WSL espelhado bloqueia tudo que chega). Nunca
encaminhe a 3001 no roteador nem a ponha no túnel: o painel não tem login.

```powershell
New-NetFirewallRule -DisplayName "Call Grafana" -Direction Inbound -Protocol TCP -LocalPort 3001 -RemoteAddress 192.168.15.0/24 -Action Allow
New-NetFirewallHyperVRule -Name CallGrafana -DisplayName "Call Grafana" -Direction Inbound -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol TCP -LocalPorts 3001 -RemoteAddresses 192.168.15.0/24 -Action Allow
```

Teste do outro PC: neste aqui, o IP da rede não alcança o WSL (só o `localhost`).

## 7. O Nexus no PC (a mídia própria, em teste)

O Nexus (`ncfcj/nexus`) é o servidor de mídia nosso que vai substituir o LiveKit. Por enquanto ele
roda **ao lado** do LiveKit, com portas próprias: o desktop continua usando o LiveKit, e o Nexus
serve para os testes com os bots dele. Ligar ou desligar o Nexus não derruba ninguém da voz.

### 7.1 Antes, uma vez

1. **Entrar no registro de imagens do GitHub.** O repositório do Nexus é privado, então a imagem
   (`ghcr.io/ncfcj/nexus-sfu`) também é. Crie um token clássico em GitHub > Settings > Developer
   settings > Personal access tokens, só com **`read:packages`**, e no Ubuntu do WSL:

   ```bash
   docker login ghcr.io -u ncfcj   # cole o token como senha
   ```

   Faça com o mesmo usuário do WSL que roda o `call-deploy` (o da seção 3.8): o login fica no
   `~/.docker/config.json` dele, e o deploy automático usa esse login para baixar as imagens novas.

2. **A porta da mídia.** Encaminhe no roteador **7892/UDP** para o IP do PC (`192.168.15.10`), e
   libere nos dois firewalls, no **PowerShell (Admin)**:

   ```powershell
   New-NetFirewallRule -DisplayName "Call Nexus UDP" -Direction Inbound -Protocol UDP -LocalPort 7892 -Action Allow
   New-NetFirewallHyperVRule -Name CallNexusUDP -DisplayName "Call Nexus UDP" -Direction Inbound -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol UDP -LocalPorts 7892 -Action Allow
   ```

3. **O token do deploy vendo o Nexus.** No GitHub > Settings > Developer settings > Fine-grained
   tokens, edite o token do deploy (seção 3.8) e, em **Repository access**, acrescente o
   `ncfcj/nexus`. A permissão é a mesma (**Deployments: Read and write**). O valor do token não
   muda, então o `github.env` continua igual.

4. **A chave de leitura do Nexus.** O app desktop depende do `nexus-cliente`, e o Cargo resolve o
   workspace inteiro, então o build do server também baixa o `ncfcj/nexus`. Ele usa a mesma deploy
   key do CI (a `nexus-deploy`, só leitura; a pública fica em Nexus > Settings > Deploy keys).
   Copie a privada para o WSL, com o usuário do `call-deploy`:

   ```bash
   cp /mnt/c/caminho/da/nexus-deploy ~/call-env/nexus-deploy && chmod 600 ~/call-env/nexus-deploy
   ```

   Sem ela, o `atualizar.sh` para antes de compilar e avisa. A chave entra no build como segredo
   (`nexus_ssh` no `compose.yaml`) e não fica na imagem.

O túnel não ganha nome novo: os apps abrem a sinalização em `wss://callserver.com.br/nexus/rtc`, e
o server repassa para o `nexus:7890` dentro do compose. Só a mídia (UDP) chega direto no Nexus.

### 7.2 Ligar

```bash
~/call/deploy/wsl/nexus.sh ligar
```

Ele gera o segredo na primeira vez (`~/call-env/nexus.env`), põe `NEXUS_URL` e `NEXUS_SEGREDO` no
`call.env`, sobe o Nexus e recria o server. Depois disso, o `atualizar.sh` e o deploy pelo GitHub
sobem o Nexus junto (o `comum.sh` liga o perfil quando o `nexus.env` existe).

- Além do IP público, o Nexus anuncia o IP do PC na rede de casa e o do próprio contêiner
  (`CALL_NEXUS_IPS_LOCAIS`, calculado pelo `comum.sh`). O roteador da Vivo não devolve para dentro
  o que vai ao IP público, então quem está em casa (e os bots do teste) entra por eles.
- O IP público vem do STUN ao subir e de novo a cada 5 minutos: se o IP de casa mudar, quem entra
  depois já recebe o novo, sem reiniciar.
- A sinalização passa pelo server: reiniciar o server (deploy, `atualizar.sh`) derruba a
  sinalização de quem estiver no Nexus, e o app precisa reconectar.
- Os avisos de entrou e saiu vão direto ao server (`/nexus/avisos`), assinados com o segredo. Por
  enquanto só aparecem no log do server.
- As métricas entram no Prometheus do painel (6.6) como o alvo `nexus`.

### 7.3 Deploy pelo GitHub

No repositório do Nexus: **Actions → Deploy → Run workflow** (padrão: o último commit da main). O
workflow confere que o commit está na main com a CI verde, publica a imagem
`ghcr.io/ncfcj/nexus-sfu:sha-xxxxxxx` e cria um deployment. Em até 1 minuto, o `call-deploy` do PC
roda `nexus.sh atualizar <commit>`:

- baixa a imagem do commit e recria o contêiner do Nexus com ela;
- se ela não ficar saudável em 60 s, volta para a anterior;
- grava o resultado na página Deployments do repositório do Nexus.

A imagem no ar fica em `~/call-env/nexus-imagem`, e o `atualizar.sh` do Call a mantém. Antes do
primeiro deploy, o `nexus.sh ligar` usa a `main`. O server do Call não é reiniciado, mas quem
estiver numa sala do Nexus cai e precisa entrar de novo.

À mão, no PC: `~/call/deploy/wsl/nexus.sh atualizar <commit>`.

### 7.4 Testar

```bash
~/call/deploy/wsl/nexus.sh estado          # o contêiner, o IP anunciado e as métricas
~/call/deploy/wsl/nexus.sh teste 60 5      # 5 bots por 60 minutos, e o que cada um recebeu
```

Os bots rodam na rede do compose e entram pelo IP do contêiner do Nexus, então o teste mede o
Nexus, não o caminho pela internet (esse se confere com alguém de fora de casa). O aceite da Etapa 1 do Nexus é a hora com
5 bots **sem quadro faltando** e com a memória do Nexus estável (`docker stats call-nexus-1`).

## 8. O CI da main neste PC (runners do GitHub Actions)

Os jobs da `main` do Call e do Nexus podem rodar aqui em vez de nos runners do GitHub: um runner
no Ubuntu do WSL e outro no Windows, para cada repositório. O passo a passo está em
[`deploy/runner/LEIA.md`](../runner/LEIA.md). Antes, suba a memória do WSL (seção 2.4): compilar o
Call pede mais que 4 GB.
