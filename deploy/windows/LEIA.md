# O Call num PC com Windows 11

Guia de instalação do servidor em casa. A spec é `.scratch/servidor-em-casa/spec.md`. Cada seção
corresponde a uma issue e é completada no PR dela.

Regras para o guia todo:

- Os comandos são do **PowerShell como administrador** (botão direito no Iniciar → "Terminal
  (Admin)"), no PC servidor.
- **Senhas e chaves nunca vão para o git, para o chat nem para arquivos fora do lugar indicado.**
  Guarde cada uma num gerenciador de senhas assim que ela for criada.
- O PC servidor não precisa do Rust nem do repositório para rodar. Para ter os scripts lá, baixe o
  repositório (`git clone` ou o ZIP do GitHub) numa pasta qualquer, por exemplo `C:\Call-repo`.

## 1. O Windows

Para o PC ficar sempre no ar e voltar sozinho depois de uma queda (spec, seção 1).

1. **Energia:** sem suspensão, sem hibernação e sem desligar o disco, na tomada.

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
4. **Perfil da rede:** confira com `Get-NetConnectionProfile`.
   - "Public" é o mais fechado e serve: o túnel (issue 05) não precisa de nenhuma entrada.
   - Use "Private" só se o deploy for pelo compartilhamento de rede (decisão 7 da spec).
5. **Login:** não é preciso deixar ninguém logado. O Postgres e, depois, o Call rodam como serviços
   e sobem com o Windows.

## 2. Postgres (issue 03)

### 2.1 Escolher a versão

O `pg_dump` da migração (issue 09) roda neste PC, e a versão dele precisa ser **igual ou maior**
que a do Neon.

1. No painel do Neon, veja a versão do Postgres do projeto (Settings → General, ou na tela do
   projeto).
2. Instale a **17**, a mesma do desenvolvimento (`docker-compose.yml`), se o Neon estiver na 17 ou
   abaixo. Se o Neon estiver na 18, instale a 18.

### 2.2 Instalar

1. Baixe o instalador oficial em <https://www.postgresql.org/download/windows/> (o link leva ao
   instalador da EDB).
2. Na instalação:
   - **Componentes:** só "PostgreSQL Server" e "Command Line Tools". O pgAdmin e o Stack Builder
     não são necessários.
   - **Pasta dos dados:** a padrão.
   - **Senha do superusuário `postgres`:** uma senha forte, guardada no gerenciador de senhas. Ela
     só serve para administrar e não vai para o Call.
   - **Porta:** 5432.
   - **Locale:** o padrão.
3. No fim, desmarque a abertura do Stack Builder.

O instalador cria o serviço `postgresql-x64-<versão>`, com início automático.

### 2.3 Escutar só na própria máquina

O instalador deixa o Postgres escutando em todas as interfaces (`listen_addresses = '*'`). Ninguém
de fora precisa dele:

```powershell
$versao = 17   # ou 18, conforme a 2.1
$conf = "C:\Program Files\PostgreSQL\$versao\data\postgresql.conf"
(Get-Content $conf) -replace "^#?\s*listen_addresses\s*=.*", "listen_addresses = 'localhost'" |
    Set-Content $conf -Encoding ascii
Select-String -Path $conf -Pattern "^listen_addresses"
Restart-Service "postgresql-x64-$versao"
```

A última linha antes do `Restart-Service` precisa mostrar `listen_addresses = 'localhost'`.

### 2.4 Firewall

Com o Postgres só no `localhost`, o firewall é uma segunda camada. Desligue qualquer regra de
entrada que libere o Postgres (o instalador pode ter criado uma):

```powershell
$porta = Get-NetFirewallPortFilter -Protocol TCP | Where-Object LocalPort -eq 5432 | Get-NetFirewallRule
$programa = Get-NetFirewallApplicationFilter | Where-Object Program -like "*PostgreSQL*" | Get-NetFirewallRule
@($porta) + @($programa) | Where-Object { $_ -and $_.Direction -eq "Inbound" -and $_.Action -eq "Allow" } |
    Sort-Object Name -Unique | Disable-NetFirewallRule -PassThru | Select-Object DisplayName
```

Ele lista as regras que desligou. Uma lista vazia também está certa.

### 2.5 O papel e o banco do Call

O Call usa um papel próprio, `call`, sem superusuário, dono do banco `call`.

1. Gere uma senha só com letras e números, para ela caber na `DATABASE_URL` sem escapes. Guarde-a
   no gerenciador de senhas.

   ```powershell
   $b = New-Object byte[] 24
   [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($b)
   [Convert]::ToBase64String($b) -replace "[+/=]", ""
   ```

2. Crie o papel e o banco. O `psql` pede a senha do `postgres`; o `\password` pede a senha nova do
   `call` duas vezes, sem mostrá-la nem guardá-la no histórico.

   ```powershell
   $psql = "C:\Program Files\PostgreSQL\$versao\bin\psql.exe"
   & $psql -U postgres -h localhost
   ```

   Dentro do `psql`:

   ```sql
   CREATE ROLE call LOGIN;
   \password call
   CREATE DATABASE call OWNER call ENCODING 'UTF8' TEMPLATE template0;
   \q
   ```

3. A senha do `call` vai, mais tarde, só para a `DATABASE_URL` do `.env` do serviço (issue 04):
   `postgres://call:<senha>@localhost:5432/call`. Não precisa anotá-la em nenhum outro lugar além
   do gerenciador de senhas.

### 2.6 Conferir

Com o repositório no PC, rode o script de conferência. Ele não muda nada e pede a senha do `call`
uma vez:

```powershell
powershell -ExecutionPolicy Bypass -File C:\Call-repo\scripts\conferir-postgres-pc.ps1
```

Ele confere:

- o serviço rodando e com início automático;
- a porta 5432 escutando só em `127.0.0.1` e `::1`;
- nenhuma regra de entrada liberando o Postgres;
- o login do `call` no banco `call`;
- que o `call` não é superusuário e que o banco é UTF8;
- a versão.

Depois, **reinicie o PC sem fazer login** e, de outra máquina da rede, confira que a porta não
responde:

```powershell
Test-NetConnection <ip do servidor> -Port 5432
```

Tem de dar `TcpTestSucceeded : False`. Faça login de novo e rode o script mais uma vez: o serviço
precisa ter subido sozinho.
