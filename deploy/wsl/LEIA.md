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

Não acrescente `networkingMode=mirrored`: no modo padrão, o que escuta no `127.0.0.1` do WSL não
aparece na rede de casa. Aplique com `wsl --shutdown`.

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
