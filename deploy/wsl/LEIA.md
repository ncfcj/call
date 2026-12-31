# O Call num PC com Windows 11, em Docker no WSL

Guia de instalação do servidor em casa. A spec é `.scratch/servidor-em-casa/spec.md`. Cada seção
corresponde a uma issue e é completada no PR dela.

Regras para o guia todo:

- **PowerShell (Admin)** quer dizer o Terminal como administrador, no Windows do PC servidor (botão
  direito no Iniciar → "Terminal (Admin)"). **Ubuntu** quer dizer o terminal do Ubuntu do WSL.
- **Senhas, chaves e tokens nunca vão para o git, para o chat nem para arquivos fora do lugar
  indicado.** Guarde cada um num gerenciador de senhas assim que for criado.
- **`IP-DO-PC` e `REDE-DE-CASA`** nos comandos são para trocar antes de rodar: o IP do PC servidor na
  rede de casa (ex.: `192.168.0.10`) e a faixa dela (ex.: `192.168.0.0/24`). O `ipconfig` mostra os
  dois. O repositório é público: não escreva os valores de verdade aqui.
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

Deixe a hora por conta do WSL, que já a copia do Windows. No Ubuntu 24.04, o `systemd-timesyncd` disputa
o relógio com ele, e o relógio pode andar no ritmo errado:

```bash
sudo systemctl disable --now systemd-timesyncd
```

### 2.4 O WSL ligado e com memória limitada

Crie (ou edite) o arquivo `%UserProfile%\.wslconfig` no Windows, com o Bloco de Notas:

```ini
[wsl2]
# Teto de memória da VM do WSL: os tetos dos contêineres (o mem_limit do compose.yaml) somam 3,75 GB,
# e o resto é do Ubuntu. Com o runner do GitHub no PC, mais: deploy/runner/LEIA.md.
memory=6GB
# Não desligar a VM por ociosidade.
vmIdleTimeout=-1

[general]
# Nem a distro, que tem a sua própria espera (15 s por padrão). Serviço do systemd não conta como uso.
instanceIdleTimeout=-1
```

São duas esperas diferentes. Quem segura o Ubuntu ligado é a tarefa da seção 2.5; estas opções são a
segunda proteção. Um WSL antigo ignora a opção que não conhece: veja a sua versão com `wsl --version`.

Numa instalação nova, não acrescente `networkingMode=mirrored` agora: ele só entra com a voz no PC
(seção 6). **Se a voz já roda no PC, mantenha essa linha**: sem ela, a voz para. No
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
- o `.wslconfig` com `vmIdleTimeout=-1` ou `instanceIdleTimeout=-1`, e o modo de rede em uso.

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
versão nova já rodaram. Por isso as versões só mudam o banco de forma compatível, e o `server` aceita
subir num banco com migrations mais novas que ele. Com `--ref <commit>`, ele publica um commit da
`main` (o deploy pelo GitHub, seção 3.8, usa este).

### 3.6 Comandos do dia a dia

Na pasta `~/call/deploy/wsl`:

| Para | Comando |
| --- | --- |
| Ver o estado | `docker compose ps` |
| Ver o log da API | `docker compose logs --tail 100 -f server` |
| Reiniciar a API | `docker compose restart server` |
| Parar tudo | `. ./comum.sh && docker compose stop` |
| Subir tudo | `. ./comum.sh && docker compose up -d` |

O `comum.sh` liga o que estiver configurado (túnel, Nexus, painel, Portainer) e escolhe a imagem do Nexus
que está no ar. O que foi parado à mão **não volta sozinho**, nem ao reiniciar: suba de novo.

**Nunca rode `docker compose down -v`** nem `docker volume rm call_pgdata`: o `-v` apaga o volume do
banco. O `down` sem `-v` não apaga dados.

**Limite de memória.** Cada serviço tem um teto no `compose.yaml` (`mem_limit`). Para ver o uso contra
o teto: `docker stats --no-stream`. Quem passa do teto é morto e religado sozinho. Mudou um teto? Só vale
quando o contêiner é recriado: rode `. ./comum.sh && docker compose up -d` numa hora sem chamada, porque
o banco e o Nexus reiniciam.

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

O túnel fala HTTP/2 com o Cloudflare (`TUNNEL_TRANSPORT_PROTOCOL` no `compose.yaml`): sai pela porta
7844 em TCP. Mudou o protocolo? O `atualizar.sh` não recria o `cloudflared`; rode o comando do passo 3.
O log deve mostrar quatro linhas `Registered tunnel connection` com `protocol=http2`. O Call fica
alguns segundos sem conexão, e os apps voltam sozinhos.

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
a rede de casa e **nunca** no túnel nem no roteador.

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
   New-NetFirewallRule -DisplayName "Call Portainer" -Direction Inbound -Protocol TCP -LocalPort 9443 -RemoteAddress REDE-DE-CASA -Action Allow
   New-NetFirewallHyperVRule -Name CallPortainer -DisplayName "Call Portainer" -Direction Inbound -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol TCP -LocalPorts 9443 -RemoteAddresses REDE-DE-CASA -Action Allow
   ```

4. Do outro PC: `https://IP-DO-PC:9443`. Daqui mesmo o IP da rede pode não responder: teste
   de outra máquina.

Desligar: `rm ~/call-env/portainer.ligado && docker rm -f call-portainer-1` (os dados ficam no
volume `call_portainer`).

### 3.10 O terminal do Ubuntu de outro PC da rede (SSH)

O console do Portainer só entra nos contêineres. Para rodar comandos no Ubuntu do servidor (o
`atualizar.sh`, o `nexus.sh`, um `cat ~/call-env/...`) de outro PC, use SSH. Quem entra por ele
manda no PC, igual ao Portainer: **só chave, nunca senha**, a porta só para a rede de casa e
**nunca** no túnel nem no roteador. A porta é a **2222**: com o WSL espelhado, a 22 brigaria com um
SSH do próprio Windows.

1. **No outro PC** (PowerShell comum), crie a chave e copie a parte pública. Dê uma senha à chave
   quando ela pedir: se alguém copiar o arquivo, sem a senha ele não serve. Se o PowerShell não
   conhecer o `ssh-keygen`, falta o Cliente OpenSSH do Windows: instale num PowerShell como
   administrador com `Add-WindowsCapability -Online -Name OpenSSH.Client~~~~0.0.1.0` e abra outro
   PowerShell.

   ```powershell
   ssh-keygen -t ed25519 -C "NOME-DO-PC"
   Get-Content $env:USERPROFILE\.ssh\id_ed25519.pub | Set-Clipboard
   ```

   A área de transferência é deste PC, não do servidor: leve a linha `.pub` até lá por e-mail ou
   chat. Ela não é segredo. A outra (`id_ed25519`)
   nunca sai deste PC.

2. **No servidor, no Ubuntu**, instale o SSH, cole a chave e feche a senha:

   ```bash
   sudo apt install -y openssh-server
   mkdir -p ~/.ssh && chmod 700 ~/.ssh
   echo 'ssh-ed25519 AAAA... NOME-DO-PC' >> ~/.ssh/authorized_keys   # a linha inteira do .pub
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
   New-NetFirewallRule -DisplayName "Call SSH" -Direction Inbound -Protocol TCP -LocalPort 2222 -RemoteAddress REDE-DE-CASA -Action Allow
   New-NetFirewallHyperVRule -Name CallSSH -DisplayName "Call SSH" -Direction Inbound -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol TCP -LocalPorts 2222 -RemoteAddresses REDE-DE-CASA -Action Allow
   ```

4. **No outro PC**, dê um apelido ao servidor: o PowerShell abaixo cria o `%UserProfile%\.ssh\config`.
   Troque `USUARIO` pelo usuário do Ubuntu (`whoami` no servidor):

   ```powershell
   @"
   Host servidor
       HostName IP-DO-PC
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

### 3.11 Os administradores do Call

Só as contas do `ADMIN_LOGIN` têm as funções de administrador do Call, em todos os servidores. Elas
ficam no `call.env`, pelo login (o nome de entrar, não o `@`), separadas por vírgula. Só quem mexe
neste PC muda isso. No Ubuntu do servidor, troque os logins; a linha antiga sai, e a nova vale por
inteiro:

```bash
sed -i '/^ADMIN_LOGIN=/d' ~/call-env/call.env
echo 'ADMIN_LOGIN=SEU_LOGIN,OUTRO_LOGIN' >> ~/call-env/call.env
~/call/deploy/wsl/atualizar.sh
```

Para tirar todos, rode só a primeira linha e o `atualizar.sh`. Um login que não é de nenhuma conta é
ignorado, com um aviso no log do server.

### 3.12 Os tetos de servidores e canais

Cada pessoa é dona de até 2 servidores, e cada servidor tem até 2 canais de texto e 2 de voz. Para
mudar, ponha os números no `call.env` e reinicie o server. No Ubuntu do servidor, com 5 de cada:

```bash
sed -i '/^MAX_GUILDS_PER_OWNER=/d; /^MAX_CHANNELS_PER_KIND=/d' ~/call-env/call.env
printf 'MAX_GUILDS_PER_OWNER=5\nMAX_CHANNELS_PER_KIND=5\n' >> ~/call-env/call.env
~/call/deploy/wsl/atualizar.sh
```

Baixar um número não apaga nada: quem já passou dele fica com o que tem e só não cria mais.

As músicas que os grupos enviam moram no banco e, somadas, ocupam até 5.000 MB. Com o disco apertado,
ponha um `MAX_MUSIC_MB` menor no `call.env`, do mesmo jeito. Uma música de 4 minutos ocupa uns 4 MB.

As imagens das mensagens seguem a mesma regra, com o `MAX_IMAGES_MB` (também 5.000 MB sem a linha). Cada
pessoa ocupa até um quinto disso, e cada imagem sai do banco junto com a mensagem dela, em 30 dias.

### 3.13 O e-mail da conta e o código na entrada

Com a chave do Resend no `call.env`, o Call pede o e-mail no cadastro e manda um código a cada entrada
nova. Sem ela, tudo funciona como antes, sem e-mail nem código. Tirar a linha e rodar o `atualizar.sh`
desliga os dois.

**Ligue só depois de publicar os apps que conhecem o código** (Windows e Android). Quem já está dentro
continua dentro, mas um app antigo não entra numa conta que já tem e-mail: ele pede para atualizar.

Uma vez, no navegador:

1. Crie a conta em <https://resend.com> e, em Domains, adicione `avisos.callserver.com.br`. Deixe o
   rastreio de cliques e de aberturas desligado.
2. No Cloudflare, em DNS, crie os registros que o Resend mostrar (SPF e DKIM), com a nuvem cinza, e um
   TXT `_dmarc.avisos` com `v=DMARC1; p=none;`. Volte ao Resend e espere o domínio ficar "Verified".
3. Em API Keys, crie uma chave com a permissão "Sending access", só para esse domínio.

Depois, no Ubuntu do servidor. A chave é colada sem aparecer na tela nem no histórico:

```bash
read -rs CHAVE && sed -i '/^RESEND_API_KEY=/d' ~/call-env/call.env \
    && echo "RESEND_API_KEY=$CHAVE" >> ~/call-env/call.env; unset CHAVE
~/call/deploy/wsl/atualizar.sh
```

**Conferir:** crie uma conta de teste com um e-mail do Gmail e outra com um do Outlook. O código precisa
chegar na caixa de entrada, e o cabeçalho do e-mail (no Gmail, "Mostrar original") precisa dizer `PASS`
em SPF, DKIM e DMARC. Depois de algumas semanas sem falha, troque o `p=none` por `p=quarantine`.

**Trocar a chave** (todo ano, ou na hora se ela vazar): crie a nova no Resend, repita o comando acima e
só então apague a antiga.

**Alguém perdeu o acesso ao e-mail da conta?** Confirme por outro meio que é a pessoa mesmo e rode:

```bash
~/call/deploy/wsl/tirar-email.sh LOGIN_DA_PESSOA
```

O e-mail sai da conta, e os aparelhos dela saem em até 15 minutos (o que está com o Call aberto, quando
reconectar; `docker compose restart server` o força, e derruba a conexão de todos por uns segundos). Na próxima entrada, a senha basta, e o app
pede um e-mail novo. Se a pessoa não lembra a senha, este script não resolve.

## 4. O backup do banco (issue 06)

O banco mora no disco virtual do WSL: reinstalar a distro o apaga. Por isso, todo dia de madrugada,
o `deploy/wsl/backup.sh` faz um `pg_dump` para uma pasta num disco do Windows. Ele guarda os 7
backups mais novos e, antes deles, um por semana de mais 4 semanas: cerca de um mês de história.

As músicas dos grupos ficam de fora: são gigabytes que mudam pouco, e quem as enviou tem o arquivo.
Depois de voltar um backup, a biblioteca de músicas começa vazia.

As imagens das mensagens também ficam de fora, e duram só 30 dias. Depois de voltar um backup, as conversas
mostram o lugar de cada imagem antiga, sem a imagem.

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

## 6. A rede de casa para a voz

A voz (o Nexus, seção 7) roda no próprio PC. O túnel do Cloudflare só leva a sinalização (o
WebSocket); a mídia vai direto ao PC, em UDP, então esta parte depende da rede de casa e expõe o IP
de casa a quem entra na voz.

1. **IP público de verdade.** No roteador, veja o IP da WAN/Internet. Ele precisa
   ser igual ao que `https://1.1.1.1/cdn-cgi/trace` mostra em `ip=`. Se começar com `100.64` a
   `100.127`, ou for diferente, é CGNAT: peça IP público à operadora.
2. **IP fixo do PC na rede de casa:** reserve no DHCP do roteador o IP do PC (`IP-DO-PC`),
   para o encaminhamento não se perder.
3. **Encaminhar no roteador** para o IP do PC só a **7892/UDP** (seção 7.1).
4. **O WSL na rede do Windows.** No modo padrão, o Windows não repassa UDP para dentro do WSL. No
   `%UserProfile%\.wslconfig`, na seção `[wsl2]`, acrescente `networkingMode=mirrored` e aplique
   com `wsl --shutdown`. O que escuta no `127.0.0.1` continua fora da rede de casa (o
   `conferir-call-pc.ps1` confere as portas 3000 e 5432). Com o WSL espelhado, o Windows tem
   **dois** firewalls na frente do WSL: o de sempre e o do Hyper-V, que bloqueia tudo que chega por
   padrão. Cada porta é liberada nos dois.
5. **Cabo de rede**, se der: o PC serve a mídia de todos, e o Wi-Fi oscila mais.

### 6.1 Limpar o LiveKit (uma vez, depois de 12/2026)

O LiveKit saiu do Call: a voz, a tela e a câmera são só pelo Nexus. O `atualizar.sh` tira o
contêiner antigo sozinho. O resto é à mão, quando quiser:

- No roteador, apague o encaminhamento da **7881/TCP** e da **7882/UDP**.
- No **PowerShell (Admin)**, apague as regras antigas dos dois firewalls:

  ```powershell
  Remove-NetFirewallRule -DisplayName "Call LiveKit UDP","Call LiveKit TCP"
  Remove-NetFirewallHyperVRule -Name CallLiveKitUDP,CallLiveKitTCP
  ```

- No painel do túnel, apague o nome público `livekit.callserver.com.br`.
- No Ubuntu do WSL: `rm ~/call-env/livekit.env ~/call-env/livekit.yaml.sha`, e tire as linhas
  `LIVEKIT_*` do `~/call-env/call.env` (o server não as lê mais).
- O painel (7.5) passou a subir com o Nexus. Para ele abrir já no painel novo:
  `cd ~/call/deploy/wsl && docker compose -p call up -d --force-recreate grafana prometheus`.

## 7. O Nexus no PC (a voz)

O Nexus (`ncfcj/nexus`) é o servidor de mídia do Call: a voz, a tela e a câmera passam por ele.

### 7.1 Antes, uma vez

1. **Entrar no registro de imagens do GitHub.** O repositório do Nexus é privado, então a imagem
   (`ghcr.io/ncfcj/nexus-sfu`) também é. Crie um token clássico em GitHub > Settings > Developer
   settings > Personal access tokens, só com **`read:packages`**, e no Ubuntu do WSL:

   ```bash
   docker login ghcr.io -u ncfcj   # cole o token como senha
   ```

   Faça com o mesmo usuário do WSL que roda o `call-deploy` (o da seção 3.8): o login fica no
   `~/.docker/config.json` dele, e o deploy automático usa esse login para baixar as imagens novas.

2. **A porta da mídia.** Encaminhe no roteador **7892/UDP** para o IP do PC (`IP-DO-PC`), e
   libere nos dois firewalls (seção 6, item 4), no **PowerShell (Admin)**:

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
  (`CALL_NEXUS_IPS_LOCAIS`, calculado pelo `comum.sh`). Muitos roteadores não devolvem para dentro
  o que vai ao IP público, então quem está em casa (e os bots do teste) entra por eles.
- O IP público vem do STUN ao subir e de novo a cada 10 segundos: se o IP de casa mudar, quem entra
  depois já recebe o novo, sem reiniciar.
- A sinalização passa pelo server: reiniciar o server (deploy, `atualizar.sh`) corta a
  sinalização de quem estiver na voz. A mídia não passa por ele: do app 0.29.0 em diante, a chamada
  continua e a sinalização volta sozinha. Os apps mais antigos saem e entram de novo.
- Os avisos de entrou e saiu vão direto ao server (`/nexus/avisos`), assinados com o segredo: é
  por eles que o Call sabe quem está em cada canal de voz e encerra a chamada privada que esvaziou.
  A cada 30 s o server também pergunta ao Nexus quem está em cada sala (`POST /call`, assinado),
  para corrigir um aviso perdido. Tirar alguém da chamada (moderação, canal apagado) usa a mesma
  rota.
- Sobem junto o painel da voz (7.5) e os logs (7.7).

### 7.3 Deploy pelo GitHub

No repositório do Nexus: **Actions → Deploy → Run workflow** (padrão: o último commit da main). O
workflow confere que o commit está na main com a CI verde, publica a imagem
`ghcr.io/ncfcj/nexus-sfu:sha-xxxxxxx` e cria um deployment. Em até 1 minuto, o `call-deploy` do PC
roda `nexus.sh atualizar <commit>`:

- baixa a imagem do commit e recria o contêiner do Nexus com ela;
- se ela não ficar saudável em 60 s, volta para a anterior;
- grava o resultado na página Deployments do repositório do Nexus.

A imagem no ar fica em `~/call-env/nexus-imagem`, e o `atualizar.sh` do Call a mantém. Antes do
primeiro deploy, o `nexus.sh ligar` usa a `main`. O server do Call não é reiniciado; quem estiver
na voz cai por alguns segundos e o app entra de novo sozinho: a mídia vive no próprio Nexus.

À mão, no PC: `~/call/deploy/wsl/nexus.sh atualizar <commit>`.

### 7.4 Testar

```bash
~/call/deploy/wsl/nexus.sh estado          # o contêiner, o IP anunciado e as métricas
~/call/deploy/wsl/nexus.sh teste 60 5      # 5 bots por 60 minutos, e o que cada um recebeu
```

Os bots rodam na rede do compose e entram pelo IP do contêiner do Nexus, então o teste mede o
Nexus, não o caminho pela internet (esse se confere com alguém de fora de casa). O aceite da Etapa 1 do Nexus é a hora com
5 bots **sem quadro faltando** e com a memória do Nexus estável (`docker stats call-nexus-1`).

### 7.5 O painel da voz (Grafana)

Abra **`http://localhost:3001`** neste PC (de outro PC da casa, veja abaixo). Abre direto no
painel **Call — voz (Nexus)**: salas abertas, pessoas na voz, tráfego de mídia (a saída pesa na
banda de subida de casa), pacotes por segundo (os ignorados e os envios falhos), quadros de vídeo
repassados e pedidos de quadro-chave, e tokens recusados. Atualiza a cada 10 s e guarda 30 dias.

- O Prometheus lê as métricas do Nexus a cada 15 s e não sai da rede do compose.
- Sem login e só para ver (sem editar nem o Explore). Não há conta de admin para entrar.
  `CALL_GRAFANA_PORTA` troca a porta.
- O painel vem do git (`deploy/wsl/painel/grafana/dashboards/nexus.json`): para mudar, edite o
  JSON e suba de novo.
- Os logs dos contêineres ficam em outro painel do mesmo Grafana (7.7).

**De outro PC da casa:** `http://IP-DO-PC:3001`. Antes, no **PowerShell (Admin)**, libere a
3001 só para a rede de casa, nos dois firewalls (o do WSL espelhado bloqueia tudo que chega). Nunca
encaminhe a 3001 no roteador nem a ponha no túnel: o painel não tem login.

```powershell
New-NetFirewallRule -DisplayName "Call Grafana" -Direction Inbound -Protocol TCP -LocalPort 3001 -RemoteAddress REDE-DE-CASA -Action Allow
New-NetFirewallHyperVRule -Name CallGrafana -DisplayName "Call Grafana" -Direction Inbound -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol TCP -LocalPorts 3001 -RemoteAddresses REDE-DE-CASA -Action Allow
```

Teste do outro PC: neste aqui, o IP da rede não alcança o WSL (só o `localhost`).

### 7.6 Medir a tela por 1 hora (no PC com Windows)

O exemplo `medir_tela` transmite uma tela pelo Nexus e assiste a ela no mesmo processo, com o
código real do app, e mostra a memória e os quadros por segundo a cada 2 s. No fim, o resumo diz o
pico e quanto a memória cresceu por hora depois do primeiro minuto: perto de zero é sem vazamento.
No repositório do Nexus e no do Call, no PowerShell:

```powershell
# Terminal 1, no ncfcj/nexus: um Nexus local
$env:NEXUS_SEGREDO = "um-segredo-qualquer-com-mais-de-32-caracteres"
cargo run --release -p nexus-sfu
# Terminal 2, no ncfcj/call: 1 hora em 1080p60, com a janela do que chega, salvando o resultado
$env:NEXUS_SEGREDO = "um-segredo-qualquer-com-mais-de-32-caracteres"
cargo run --release -p call-desktop --example medir_tela -- 3600 --qualidade 1080x60 --janela | Tee-Object medir-tela.txt
```

Outras opções estão no começo de `desktop/examples/medir_tela.rs` (outra fonte, com o som da
janela, sem a prévia). O codificador vai pela placa de vídeo quando ela tem um (o log do app diz
"codificador por hardware"); para comparar com o OpenH264, rode de novo com
`$env:CALL_CODIFICADOR = "software"`. A memória do Nexus no servidor de verdade se vê no painel (7.5) ou com
`docker stats call-nexus-1`.

### 7.7 Os logs (Loki)

No mesmo Grafana: **`http://localhost:3001/d/call-logs`** (de outro PC da casa,
`http://IP-DO-PC:3001/d/call-logs`). O painel **Call — logs** mostra os logs de todos os
contêineres do compose, com filtro por serviço (`server`, `nexus`, `db`, `cloudflared`...), por
nível e por texto.

- O **Alloy** lê os logs pelo Docker, o **Loki** os guarda, e o Grafana mostra. Só o Grafana tem
  porta aberta.
- **Prazo: 24 horas** (`retention_period` em `painel/loki.yaml`). Passou disso, a busca não acha
  mais, e o arquivo sai do disco em até cerca de 3 horas. O `docker compose logs` continua como
  antes, com o limite dele (até 100 MB por serviço, sem prazo).
- Os logs têm ids de usuário, quem entrou em qual chamada e o IP de login recusado, e o painel não
  tem login: quem estiver na rede de casa com a 3001 liberada (7.5) consegue ler. Nunca ponha a
  3001 no túnel nem no roteador.
- Do deploy (`journalctl -u call-deploy`) e do backup (`journalctl -u call-backup`) os logs ficam
  no Ubuntu, fora do Loki.

**Ligar pela primeira vez**, no Ubuntu, depois de atualizar o código (3.5 ou 3.8). Dali em diante
o `atualizar.sh` e o deploy pelo GitHub fazem isto sozinhos:

```bash
cd ~/call/deploy/wsl && . ./comum.sh && docker compose up -d --force-recreate prometheus loki alloy grafana
```

**Pelo terminal**, de qualquer PC que abra o Grafana, sem SSH (no PowerShell, use `curl.exe`). As
últimas 100 linhas do Nexus na última hora:

```bash
curl -sG http://IP-DO-PC:3001/api/datasources/proxy/uid/loki/loki/api/v1/query_range \
    --data-urlencode 'query={servico="nexus"}' --data-urlencode since=1h --data-urlencode limit=100
```

Só os erros do server: `query={servico="server"} | detected_level="error"`. Se algo não aparecer:
`docker compose logs --tail 30 alloy loki`.

## 8. O CI da main neste PC (runners do GitHub Actions)

Os jobs da `main` do Call e do Nexus podem rodar aqui em vez de nos runners do GitHub: um runner
no Ubuntu do WSL e outro no Windows, para cada repositório. O passo a passo está em
[`deploy/runner/LEIA.md`](../runner/LEIA.md). Antes, suba a memória do WSL (seção 2.4): compilar o
Call pede mais que os 6 GB da seção 2.4.
