# Conferência da issue 03 do servidor em casa: o WSL e o Docker do PC servidor estão como o
# deploy\wsl\LEIA.md manda. Só lê; não muda nada.
#
# Uso, no Windows do PC servidor:
#   powershell -ExecutionPolicy Bypass -File scripts\conferir-wsl-pc.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\conferir-wsl-pc.ps1 -Distro Ubuntu

param([string]$Distro = "Ubuntu-24.04", [string]$Tarefa = "Call - WSL")

$ErrorActionPreference = "Stop"
$Api = ""
. "$PSScriptRoot\comum.ps1"
# Sem isto, o wsl.exe responde em UTF-16 e as comparações falham.
$env:WSL_UTF8 = "1"

Write-Host "Tarefa do Agendador"
$t = Get-ScheduledTask -TaskName $Tarefa -ErrorAction SilentlyContinue
Test-Step "a tarefa '$Tarefa' existe" ($null -ne $t) "(veja a seção 2.5)"
if ($t) {
    Test-Step "ligada" ($t.State -ne "Disabled") "(estado: $($t.State))"
    $boot = @($t.Triggers | Where-Object { $_.CimClass.CimClassName -eq "MSFT_TaskBootTrigger" })
    Test-Step "dispara ao iniciar o Windows" ($boot.Count -gt 0)
    Test-Step "roda sem ninguém logado (senha guardada)" ($t.Principal.LogonType -eq "Password") "(tipo: $($t.Principal.LogonType))"
    Test-Step "chama o wsl da distro $Distro" ("$($t.Actions[0].Arguments)" -match [regex]::Escape("-d $Distro")) "(argumentos: $($t.Actions[0].Arguments))"
}

Write-Host "`nDistro"
# Antes de qualquer comando dentro dela: um `wsl -d` ligaria a distro e mascararia o resultado.
$rodando = @(wsl.exe -l --running -q | ForEach-Object { $_.Trim() } | Where-Object { $_ })
Test-Step "$Distro já estava rodando" ($rodando -contains $Distro) "(rodando: $($rodando -join ', '))"
$linha = wsl.exe -l -v | Where-Object { $_ -match "^\*?\s*$([regex]::Escape($Distro))\s" }
Test-Step "em WSL 2" ("$linha" -match "\s2\s*$") "($linha)"

# Só o stdout: no PowerShell 5.1, qualquer linha no stderr de um programa vira erro.
function Invoke-Wsl([string[]]$Comando) {
    $ErrorActionPreference = "Continue"
    $saida = wsl.exe -d $Distro --exec @Comando 2>$null
    return "$saida".Trim()
}
$pid1 = Invoke-Wsl "cat", "/proc/1/comm"
Test-Step "systemd como PID 1" ($pid1 -eq "systemd") "(PID 1: $pid1; veja a seção 2.2)"
$docker = Invoke-Wsl "systemctl", "is-active", "docker"
Test-Step "serviço docker ativo" ($docker -eq "active") "($docker; veja a seção 2.3)"
$habilitado = Invoke-Wsl "systemctl", "is-enabled", "docker"
Test-Step "docker sobe com o systemd" ($habilitado -eq "enabled") "($habilitado)"
$versao = Invoke-Wsl "docker", "info", "--format", "{{.ServerVersion}}"
Test-Step "docker sem sudo" ($LASTEXITCODE -eq 0 -and $versao -match "^\d") "($versao)"
$contexto = Invoke-Wsl "docker", "info", "--format", "{{.OperatingSystem}}"
Test-Step "Docker Engine do Ubuntu, não o Docker Desktop" ($contexto -notmatch "Docker Desktop") "($contexto)"

Write-Host "`n.wslconfig"
$arquivo = Join-Path $env:UserProfile ".wslconfig"
$conf = if (Test-Path $arquivo) { Get-Content $arquivo -Raw } else { "" }
# O app "Configurações do WSL" grava instanceIdleTimeout em [general]; à mão, vmIdleTimeout em [wsl2].
Test-Step "o WSL não desliga por ociosidade (vmIdleTimeout ou instanceIdleTimeout = -1)" `
    ($conf -match "(?mi)^\s*(vm|instance)IdleTimeout\s*=\s*-1\s*$") "(veja a seção 2.4)"
# O modo mirrored, que o LiveKit no PC pede (issue 12), põe o WSL na rede de casa: o que importa é
# que só o 127.0.0.1 escute, e o conferir-call-pc.ps1 confere as portas 3000 e 5432 na rede.
if ($conf -match "(?mi)^\s*networkingMode\s*=\s*mirrored") {
    Write-Host "  rede do WSL: mirrored (as portas do Call são conferidas no conferir-call-pc.ps1)"
}
if ($conf -match "(?m)^\s*memory\s*=\s*(\S+)") { Write-Host "  teto de memória: $($Matches[1])" }

$uptime = Invoke-Wsl "uptime", "-s"
Write-Host "`n  Ubuntu ligado desde: $uptime (depois de reiniciar sem login, precisa ser antes do seu login)"

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Tudo certo." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
