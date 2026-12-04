# Teste funcional da issue 02 do servidor em casa: publicado (origem https no WEB_ORIGIN), o
# servidor não sobe sem o SIGNUP_CODE, também fora do Render. Em desenvolvimento continua opcional.
#
# Não precisa de banco: a configuração é lida antes da conexão, e os casos que passam dela param no
# Postgres de mentira (porta 1).
#
# Uso (depois de `cargo build -p call-server`):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-cadastro-fechado.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-cadastro-fechado.ps1 -Exe C:\outro\call-server.exe

param([string]$Exe = "")

$ErrorActionPreference = "Stop"
$Api = ""
. "$PSScriptRoot\comum.ps1"

if (-not $Exe) {
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PSScriptRoot\..\target" }
    $Exe = Join-Path $target "debug\call-server.exe"
}
if (-not (Test-Path $Exe)) { throw "Não achei $Exe. Rode: cargo build -p call-server" }
Write-Host "Servidor: $Exe`n"

# Roda o servidor com estas variáveis e devolve o que ele escreveu até sair (ou até 20 s).
function Invoke-Server([hashtable]$Vars) {
    $info = New-Object System.Diagnostics.ProcessStartInfo $Exe
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    # Longe do repositório, para o servidor não ler o .env de desenvolvimento.
    $info.WorkingDirectory = $env:TEMP
    foreach ($name in "SIGNUP_CODE", "WEB_ORIGIN", "RENDER_EXTERNAL_URL", "SENTRY_DSN") {
        $info.EnvironmentVariables.Remove($name)
    }
    $base = @{
        DATABASE_URL       = "postgres://call:call@127.0.0.1:1/call"
        JWT_SECRET         = "segredo-de-teste-com-mais-de-32-bytes"
        LIVEKIT_URL        = "ws://localhost:7880"
        LIVEKIT_API_KEY    = "devkey"
        LIVEKIT_API_SECRET = "secret"
        BIND_ADDR          = "127.0.0.1:0"
    }
    foreach ($k in $base.Keys) { $info.EnvironmentVariables[$k] = $base[$k] }
    foreach ($k in $Vars.Keys) { $info.EnvironmentVariables[$k] = $Vars[$k] }
    $p = [System.Diagnostics.Process]::Start($info)
    $err = $p.StandardError.ReadToEndAsync()
    $out = $p.StandardOutput.ReadToEndAsync()
    if (-not $p.WaitForExit(20000)) { $p.Kill(); $p.WaitForExit() }
    return $err.Result + $out.Result
}

Write-Host "Publicado (origem https)"
$s = Invoke-Server @{ WEB_ORIGIN = "https://call.exemplo.com.br" }
Test-Step "sem SIGNUP_CODE, não sobe" ($s -match "defina SIGNUP_CODE") $s
$s = Invoke-Server @{ WEB_ORIGIN = "http://localhost:8080,https://call.exemplo.com.br" }
Test-Step "basta uma origem https na lista" ($s -match "defina SIGNUP_CODE") $s
$s = Invoke-Server @{ WEB_ORIGIN = "https://call.exemplo.com.br"; SIGNUP_CODE = "curto" }
Test-Step "código curto, não sobe" ($s -match "16 caracteres") $s
$s = Invoke-Server @{ WEB_ORIGIN = "https://call.exemplo.com.br"; SIGNUP_CODE = "codigo-com-16-ab" }
Test-Step "com o código, passa da configuração (para no banco)" ($s -match "Postgres" -and $s -notmatch "SIGNUP_CODE") $s

Write-Host "`nRender"
$s = Invoke-Server @{ RENDER_EXTERNAL_URL = "https://x.onrender.com" }
Test-Step "sem SIGNUP_CODE, continua não subindo" ($s -match "defina SIGNUP_CODE") $s

Write-Host "`nDesenvolvimento"
$s = Invoke-Server @{}
Test-Step "origens locais sem código: passa da configuração" ($s -match "Postgres" -and $s -notmatch "SIGNUP_CODE") $s

Write-Host ""
if ($script:falhas -eq 0) {
    Write-Host "Tudo certo." -ForegroundColor Green
} else {
    Write-Host "$($script:falhas) passo(s) falharam." -ForegroundColor Red
    exit 1
}
