# Conferência do Call no PC servidor (issues 03, 04 e 06), para rodar depois de reiniciar o PC sem
# fazer login: o WSL e o Docker (o conferir-wsl-pc.ps1), os contêineres, o /health, se o Call subiu
# antes do login, se as portas estão fechadas para a rede de casa, os segredos e o backup.
# Só lê; não muda nada.
#
# Uso, no Windows do PC servidor, logo depois de entrar:
#   powershell -ExecutionPolicy Bypass -File scripts\conferir-call-pc.ps1
# Os outros parâmetros servem ao teste (outro projeto do compose, outra porta, outra pasta).

param(
    [string]$Distro = "Ubuntu-24.04",
    [string]$Projeto = "call",
    [int]$Porta = 3000,
    [string]$Segredos = "~/call-env",
    [switch]$PularWsl
)

$ErrorActionPreference = "Stop"
$Api = ""
. "$PSScriptRoot\comum.ps1"
$env:WSL_UTF8 = "1"

# Primeiro, antes de qualquer comando no WSL: ele confere se a distro já estava rodando sozinha.
$falhasWsl = 0
if (-not $PularWsl) {
    Write-Host "=== O WSL e o Docker (conferir-wsl-pc.ps1)"
    & "$PSScriptRoot\conferir-wsl-pc.ps1" -Distro $Distro
    if ($LASTEXITCODE -ne 0) { $falhasWsl = 1 }
    Write-Host ""
}

# Só o stdout: no PowerShell 5.1, qualquer linha no stderr de um programa vira erro.
function Invoke-Wsl([string]$Comando) {
    $ErrorActionPreference = "Continue"
    $saida = wsl.exe -d $Distro --exec bash -c $Comando 2>$null
    return "$saida".Trim()
}

# A hora em que o Docker diz que o contêiner subiu, no horário local.
function Get-Inicio([string]$Valor) {
    if ($Valor -notmatch "^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)") { return $null }
    $estilo = [Globalization.DateTimeStyles]::AssumeUniversal
    return [datetime]::ParseExact($Matches[1], "yyyy-MM-ddTHH:mm:ss", [Globalization.CultureInfo]::InvariantCulture, $estilo)
}

Write-Host "=== Os contêineres"
$db = Invoke-Wsl "docker inspect -f '{{.State.Status}} {{.State.Health.Status}}' $Projeto-db-1"
Test-Step "db rodando e saudável" ($db -eq "running healthy") "($db)"
$server = Invoke-Wsl "docker inspect -f '{{.State.Status}} {{.State.StartedAt}}' $Projeto-server-1"
Test-Step "server rodando" ($server -like "running *") "($server)"
$saude = Invoke-Wsl "curl -fsS --max-time 5 http://127.0.0.1:$Porta/health"
Test-Step "/health com o banco ligado" ($saude -like '*"database":true*') "($saude)"
$politica = Invoke-Wsl "docker inspect -f '{{.HostConfig.RestartPolicy.Name}}' $Projeto-db-1 $Projeto-server-1 | sort -u"
Test-Step "os dois voltam sozinhos (unless-stopped)" ($politica -eq "unless-stopped") "($politica)"

Write-Host "`n=== Subiu sem login"
# O explorer.exe nasce no login: o Call precisa ter subido antes dele.
$login = (Get-Process explorer -ErrorAction SilentlyContinue | Sort-Object StartTime | Select-Object -First 1).StartTime
$inicio = Get-Inicio ($server -replace "^running ", "")
$boot = (Get-CimInstance Win32_OperatingSystem).LastBootUpTime
Write-Host "  Windows ligado: $boot; seu login: $login; server no ar desde: $inicio"
if ($login -and $inicio) {
    Test-Step "o server subiu antes do seu login" ($inicio -lt $login) "(se reiniciou o server depois do boot, reinicie o PC sem entrar, espere 5 min e rode de novo)"
} else {
    Test-Step "o server subiu antes do seu login" $false "(não consegui ler as horas)"
}

Write-Host "`n=== Fechado para a rede de casa"
$ips = @(Get-NetIPAddress -AddressFamily IPv4 |
    Where-Object { $_.PrefixOrigin -in "Dhcp", "Manual" -and $_.IPAddress -notlike "127.*" -and $_.IPAddress -notlike "169.254.*" -and $_.InterfaceAlias -notlike "vEthernet*" } |
    Select-Object -ExpandProperty IPAddress)
Test-Step "achei o IP do PC na rede de casa" ($ips.Count -gt 0)
foreach ($ip in $ips) {
    foreach ($p in $Porta, 5432) {
        $cliente = New-Object System.Net.Sockets.TcpClient
        $aberta = $false
        try { $aberta = $cliente.ConnectAsync($ip, $p).Wait(1500) -and $cliente.Connected } catch { $aberta = $false }
        $cliente.Close()
        Test-Step "$($ip):$p fechada" (-not $aberta) "(a porta responde na rede de casa: confira o .wslconfig e o netsh portproxy)"
    }
}
Write-Host "  Confira também de outro aparelho na mesma rede (o celular): http://$($ips -join ' ou http://'):$Porta não pode abrir."

Write-Host "`n=== Os segredos"
$perm = Invoke-Wsl "stat -c %a $Segredos $Segredos/db.env $Segredos/call.env"
Test-Step "pasta 700, db.env e call.env 600" ("$perm" -eq "700 600 600") "($perm)"
$preencha = Invoke-Wsl "grep -c '=PREENCHA$' $Segredos/call.env"
Test-Step "sem PREENCHA no call.env" ($preencha -eq "0") "($preencha)"

Write-Host "`n=== O backup"
$timer = Invoke-Wsl "systemctl is-active call-backup.timer"
Test-Step "o timer call-backup ativo" ($timer -eq "active") "($timer; veja a seção 4 do LEIA.md)"
$proximo = Invoke-Wsl "systemctl show call-backup.timer -p NextElapseUSecRealtime --value"
$ultimo = Invoke-Wsl "journalctl -u call-backup --no-pager -o cat | grep 'backup concluído' | tail -1"
if ($proximo) { Write-Host "  próximo backup: $proximo" }
if ($ultimo) { Write-Host "  último: $ultimo" }

Write-Host "`n=== O túnel e o deploy"
$tunel = Invoke-Wsl "docker inspect -f '{{.State.Status}} {{.State.Health.Status}}' $Projeto-cloudflared-1"
Test-Step "cloudflared rodando e saudável" ($tunel -eq "running healthy") "($tunel; veja a seção 3.7 do LEIA.md)"
$deploy = Invoke-Wsl "systemctl is-active call-deploy.timer"
Test-Step "o timer call-deploy ativo" ($deploy -eq "active") "($deploy; veja a seção 3.8 do LEIA.md)"
$ultimoDeploy = Invoke-Wsl "journalctl -u call-deploy --no-pager -o cat | grep -E 'no ar|falhou' | tail -1"
if ($ultimoDeploy) { Write-Host "  último deploy: $ultimoDeploy" }

Write-Host ""
$total = $script:falhas + $falhasWsl
if ($total -eq 0) {
    Write-Host "Tudo certo." -ForegroundColor Green
} else {
    Write-Host "Há passos que falharam (veja acima)." -ForegroundColor Red
    exit 1
}
