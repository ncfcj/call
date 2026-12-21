# Instala um runner do GitHub Actions no Windows 11 do servidor, para UM repositório.
# No PowerShell (Admin), uma vez por repositório (cada um tem o seu token):
#   $s = "\\wsl.localhost\Ubuntu-24.04\home\<você>\call\deploy\runner\instalar-windows.ps1"
#   powershell -ExecutionPolicy Bypass -File $s -Repo ncfcj/call
#   powershell -ExecutionPolicy Bypass -File $s -Repo ncfcj/nexus
# Rodar de novo atualiza as ferramentas e registra o runner outra vez. Veja LEIA.md.
param(
    [Parameter(Mandatory = $true)][string]$Repo
)
$ErrorActionPreference = "Stop"

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "Abra o PowerShell como Administrador."
}

$curto = $Repo.Split("/")[1]
$nome = "casa-windows-$curto"
$dir = "C:\actions-runner\$curto"
# O serviço roda como "Serviço de rede": sem senha guardada e sem ser administrador.
$conta = "NT AUTHORITY\NETWORK SERVICE"

Write-Host "== 1/5 Ferramentas (nos runners do GitHub elas já vêm prontas)"
$pacotes = @(
    @{ Id = "Microsoft.PowerShell" },
    @{ Id = "Git.Git" },
    @{ Id = "NASM.NASM" },
    @{ Id = "Kitware.CMake" },
    @{ Id = "LLVM.LLVM" },
    # O compilador C++ da Microsoft (o Rust no Windows linka com ele).
    @{ Id = "Microsoft.VisualStudio.2022.BuildTools"
       Override = "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended" }
)
foreach ($p in $pacotes) {
    $argumentos = @("install", "--id", $p.Id, "-e", "--scope", "machine", "--silent",
        "--accept-source-agreements", "--accept-package-agreements")
    if ($p.Override) { $argumentos += @("--override", $p.Override) }
    & winget @argumentos
    # 0 = instalou; -1978335189 = já estava instalado e sem atualização.
    if ($LASTEXITCODE -ne 0 -and $LASTEXITCODE -ne -1978335189) {
        Write-Warning "winget $($p.Id) saiu com $LASTEXITCODE; confira depois."
    }
}
git config --system core.longpaths true

Write-Host "== 2/5 Rust para todas as contas, em C:\rust"
$env:RUSTUP_HOME = "C:\rust\rustup"
$env:CARGO_HOME = "C:\rust\cargo"
[Environment]::SetEnvironmentVariable("RUSTUP_HOME", $env:RUSTUP_HOME, "Machine")
[Environment]::SetEnvironmentVariable("CARGO_HOME", $env:CARGO_HOME, "Machine")
if (-not (Test-Path "C:\rust\cargo\bin\rustup.exe")) {
    $init = "$env:TEMP\rustup-init.exe"
    Invoke-WebRequest "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe" -OutFile $init
    & $init -y --default-toolchain stable --profile minimal --no-modify-path
}
$pathMaquina = [Environment]::GetEnvironmentVariable("Path", "Machine")
# O Git\bin traz o bash dos passos "shell: bash" (ex.: .github/actions/nexus).
foreach ($pasta in @("C:\rust\cargo\bin", "C:\Program Files\NASM", "C:\Program Files\Git\bin")) {
    if (($pathMaquina -split ";") -notcontains $pasta) { $pathMaquina = "$pathMaquina;$pasta" }
}
[Environment]::SetEnvironmentVariable("Path", $pathMaquina, "Machine")
# O serviço instala toolchains e ferramentas (cargo-llvm-cov etc.) aqui.
icacls "C:\rust" /grant "${conta}:(OI)(CI)M" /T /Q | Out-Null
# O PATH novo, para o runner gravar no .path dele.
$env:Path = [Environment]::GetEnvironmentVariable("Path", "Machine") + ";" +
    [Environment]::GetEnvironmentVariable("Path", "User")

Write-Host "== 3/5 Runner em $dir"
New-Item -ItemType Directory -Force $dir | Out-Null
if (-not (Test-Path "$dir\config.cmd")) {
    $versao = (Invoke-RestMethod "https://api.github.com/repos/actions/runner/releases/latest").tag_name.TrimStart("v")
    $zip = "$env:TEMP\actions-runner-$versao.zip"
    Invoke-WebRequest "https://github.com/actions/runner/releases/download/v$versao/actions-runner-win-x64-$versao.zip" -OutFile $zip
    Expand-Archive $zip -DestinationPath $dir -Force
}
icacls $dir /grant "${conta}:(OI)(CI)M" /T /Q | Out-Null

Write-Host "== 4/5 Registro"
# Já registrado antes: tira o serviço e a configuração local; o --replace troca o do GitHub.
if (Test-Path "$dir\.runner") {
    Get-Service "actions.runner.*$curto*" -ErrorAction SilentlyContinue | ForEach-Object {
        Stop-Service $_.Name -Force -ErrorAction SilentlyContinue
        sc.exe delete $_.Name | Out-Null
    }
    Remove-Item -Force -ErrorAction SilentlyContinue "$dir\.runner", "$dir\.credentials", "$dir\.credentials_rsaparams", "$dir\.service"
}
Write-Host "Token de registro: github.com/$Repo -> Settings -> Actions -> Runners -> New self-hosted runner"
Write-Host "(a linha `"--token XXXX`" do passo Configure; vale 1 hora)."
$seguro = Read-Host "Token" -AsSecureString
$token = [Runtime.InteropServices.Marshal]::PtrToStringAuto([Runtime.InteropServices.Marshal]::SecureStringToBSTR($seguro))

Write-Host "== 5/5 Serviço do Windows ($conta), ligado com o Windows"
Push-Location $dir
try {
    & .\config.cmd --unattended --replace --url "https://github.com/$Repo" --token $token `
        --name $nome --labels casa --work _work --runasservice --windowslogonaccount $conta
    if ($LASTEXITCODE -ne 0) { throw "config.cmd saiu com $LASTEXITCODE" }
} finally {
    Pop-Location
}
# Prioridade abaixo do normal para cada job (o cargo e o rustc herdam): o WSL com o Call e o
# Nexus no ar vem primeiro. Fica no registro, vale depois de reiniciar.
$chave = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\Runner.Worker.exe\PerfOptions"
New-Item -Force $chave | Out-Null
Set-ItemProperty $chave -Name CpuPriorityClass -Type DWord -Value 5
$servico = Get-Content "$dir\.service" -ErrorAction SilentlyContinue
Write-Host "Pronto: $nome ($servico) deve aparecer como Idle em github.com/$Repo/settings/actions/runners."
