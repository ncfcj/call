# Conferência da issue 03 do servidor em casa: o Postgres do PC servidor está como o
# deploy\windows\LEIA.md manda. Só lê; não muda nada. Pede a senha do papel `call` uma vez.
#
# Uso, no PC servidor, num PowerShell como administrador (o firewall só se lê assim):
#   powershell -ExecutionPolicy Bypass -File scripts\conferir-postgres-pc.ps1

$ErrorActionPreference = "Stop"
$Api = ""
. "$PSScriptRoot\comum.ps1"

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) { throw "Rode num PowerShell como administrador (Terminal (Admin))." }

Write-Host "Serviço"
$servico = Get-CimInstance Win32_Service -Filter "Name LIKE 'postgresql%'" | Select-Object -First 1
if (-not $servico) {
    Test-Step "serviço do Postgres instalado" $false "(nenhum serviço postgresql*; veja a seção 2.2)"
    exit 1
}
Test-Step "$($servico.Name) rodando" ($servico.State -eq "Running") "(estado: $($servico.State))"
Test-Step "início automático" ($servico.StartMode -eq "Auto") "(início: $($servico.StartMode))"

Write-Host "`nRede"
$escuta = @(Get-NetTCPConnection -LocalPort 5432 -State Listen -ErrorAction SilentlyContinue |
    Select-Object -ExpandProperty LocalAddress -Unique)
$fora = @($escuta | Where-Object { $_ -notin "127.0.0.1", "::1" })
Test-Step "escutando na 5432" ($escuta.Count -gt 0) "(nada escutando; o serviço subiu?)"
Test-Step "só em 127.0.0.1 e ::1" ($escuta.Count -gt 0 -and $fora.Count -eq 0) "(também em: $($fora -join ', '); veja a seção 2.3)"

$porta = Get-NetFirewallPortFilter -Protocol TCP | Where-Object LocalPort -eq 5432 | Get-NetFirewallRule
$programa = Get-NetFirewallApplicationFilter | Where-Object Program -like "*PostgreSQL*" | Get-NetFirewallRule
$abertas = @(@($porta) + @($programa) | Where-Object {
        $_ -and $_.Enabled -eq "True" -and $_.Direction -eq "Inbound" -and $_.Action -eq "Allow"
    } | Sort-Object Name -Unique | Select-Object -ExpandProperty DisplayName)
Test-Step "nenhuma regra de entrada liberando o Postgres" ($abertas.Count -eq 0) "(ligadas: $($abertas -join ', '); veja a seção 2.4)"

Write-Host "`nBanco"
# O caminho do serviço é "...\bin\pg_ctl.exe" runservice ...; o psql fica ao lado.
$bin = Split-Path ($servico.PathName -replace '^"?([^"]*pg_ctl\.exe).*$', '$1')
$psql = Join-Path $bin "psql.exe"
$sql = "select current_user, (select rolsuper from pg_roles where rolname = current_user), " +
    "pg_encoding_to_char(encoding), current_setting('server_version') " +
    "from pg_database where datname = current_database()"
Write-Host "  (o psql vai pedir a senha do papel call)"
$linha = & $psql -U call -h localhost -d call -At -F "|" -c $sql
$ok = $LASTEXITCODE -eq 0 -and $linha
Test-Step "login do call no banco call" $ok "(veja a seção 2.5)"
if ($ok) {
    $usuario, $super, $encoding, $versao = "$linha".Split("|")
    Test-Step "call não é superusuário" ($super -eq "f")
    Test-Step "banco em UTF8" ($encoding -eq "UTF8") "(encoding: $encoding)"
    Write-Host "  versão do Postgres: $versao (precisa ser igual ou maior que a do Neon)"
}

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Tudo certo." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
