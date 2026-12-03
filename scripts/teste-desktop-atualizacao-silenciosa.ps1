# Teste da atualização silenciosa (issue 01 de .scratch\atualizacao-silenciosa): o instalador
# roda sem janela, baixado antes, na abertura, pelo botão ou ao fechar, e a falha aparece.
#
# Um servidor local serve um latest.json com a versão 9.9.9 que aponta para o instalador
# assinado do último release; o app de desenvolvimento aponta para ele pelo CALL_UPDATE_URL.
# Cada cenário reinstala o Call de verdade (a versão do release) por cima do instalado.
#
# Uso (com o Call instalado e fechado; por padrão contra a API de produção):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-atualizacao-silenciosa.ps1

param([string]$Api = "https://call-70hr.onrender.com", [int]$Porta = 8765)

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$base = "http://localhost:$Porta/"
$config = "$env:APPDATA\Call\config.txt"
$chave = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Call"
if (-not (Test-Path $chave)) { throw "instale o Call pelo release antes: o teste reinstala por cima" }
if (Get-Process call-desktop -ErrorAction SilentlyContinue) { throw "feche o Call antes (o instalado e o de desenvolvimento)" }

Write-Host "Pegando o latest.json do último release..."
$real = Invoke-RestMethod "https://github.com/ncfcj/call/releases/latest/download/latest.json"
Write-Host "Compilando o app..."
cargo build -q -p call-desktop
if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }
$exe = Join-Path (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory "debug\call-desktop.exe"
$backup = if (Test-Path $config) { [IO.File]::ReadAllText($config) } else { $null }

# Serve o latest.json uma vez só: o Call que o instalador reabre não acha a 9.9.9 de novo.
function Start-Servidor([string]$assinatura) {
    $json = @{
        version   = "v9.9.9"
        pub_date  = $real.pub_date
        url       = $real.url
        signature = $assinatura
        format    = "nsis"
        notes     = "- Novidade de teste."
    } | ConvertTo-Json
    Start-Job -ArgumentList $base, $json -ScriptBlock {
        param($base, $json)
        $listener = New-Object System.Net.HttpListener
        $listener.Prefixes.Add($base)
        $listener.Start()
        $servido = $false
        while ($true) {
            # Espera em fatias: um GetContext() bloqueado não deixa o Stop-Job parar o job.
            $pedido = $listener.GetContextAsync()
            while (-not $pedido.Wait(200)) {}
            $ctx = $pedido.Result
            if ($ctx.Request.Url.AbsolutePath -eq "/latest.json" -and -not $servido) {
                $servido = $true
                $bytes = [System.Text.Encoding]::UTF8.GetBytes($json)
                $ctx.Response.ContentType = "application/json"
                $ctx.Response.OutputStream.Write($bytes, 0, $bytes.Length)
            } else {
                $ctx.Response.StatusCode = 404
            }
            $ctx.Response.Close()
        }
    }
}

# O registro de uma atualização anterior que não terminou (vazio: sem registro).
function Set-Registro([string]$versao) {
    $linhas = @()
    if (Test-Path $config) { $linhas = @(Get-Content $config -Encoding UTF8 | Where-Object { $_ -notmatch "^updating=" }) }
    if ($versao) { $linhas += "updating=$versao" }
    # Sem BOM: o app lê a primeira linha como chave.
    [IO.File]::WriteAllLines($config, [string[]]$linhas, (New-Object Text.UTF8Encoding $false))
}

# Roda um cenário: zera a versão no registro do Windows, abre o app e confere o que o instalador fez.
function Test-Cenario([string]$titulo, [string]$registro, [string]$assinatura, [string[]]$passos, [string[]]$itens, [bool]$instala) {
    Write-Host ""
    Write-Host $titulo -ForegroundColor Cyan
    Set-Registro $registro
    Set-ItemProperty $chave DisplayVersion "0.0.0"
    $servidor = Start-Servidor $assinatura
    try {
        $env:CALL_API_URL = $Api
        $env:CALL_UPDATE_URL = "${base}latest.json"
        Start-Process $exe | Out-Null
        foreach ($passo in $passos) { Write-Host "  $passo" }
        Read-Host "Enter quando terminar (feche o Call que abrir de novo, se abrir)"
    } finally {
        Remove-Item Env:CALL_UPDATE_URL -ErrorAction SilentlyContinue
        Stop-Job $servidor; Remove-Job $servidor
    }
    foreach ($item in $itens) {
        $resposta = Read-Host "Confere: $($item)? (s/n)"
        Test-Step $item ($resposta -eq "s")
    }
    $versao = (Get-ItemProperty $chave).DisplayVersion
    if ($instala) {
        Test-Step "o instalador rodou até o fim (o registro do Windows diz $versao)" ($versao -ne "0.0.0")
    } else {
        Test-Step "nada foi instalado" ($versao -eq "0.0.0")
        Set-ItemProperty $chave DisplayVersion $real.version.TrimStart("v")
    }
}

$assinatura = $real.signature
$quebrada = $assinatura.Substring(0, $assinatura.Length - 8) + "AAAAAAA="
try {
    Test-Cenario "1. Na abertura, sem registro de falha" "" $assinatura @(
        "O app abre direto na tela 'Atualizando o Call' e baixa."
    ) @(
        "a tela mostrou 'Versão <a atual> → 9.9.9' e 'Baixando... N%'",
        "o app fechou sem nenhuma janela do instalador, e o Call abriu de novo sozinho"
    ) $true

    Test-Cenario "2. Falha anterior, faixa e 'Reiniciar para atualizar'" "9.9.9" $assinatura @(
        "Na tela, clique 'Continuar sem atualizar' e espere a faixa do topo dizer 'pronta'.",
        "Entre num canal de voz e veja o botão; saia e clique 'Reiniciar para atualizar'."
    ) @(
        "a tela disse 'A atualização para 9.9.9 não terminou', com 'Tentar de novo', 'Instalar manualmente' e 'Continuar sem atualizar'",
        "a faixa mostrou o download e depois 'A versão 9.9.9 do Call está pronta' com 'Reiniciar para atualizar'",
        "na chamada, o botão virou 'Reiniciar depois da chamada', desligado",
        "fora da chamada, o botão fechou o app sem nenhuma janela do instalador, e o Call abriu de novo sozinho"
    ) $true

    Test-Cenario "3. Instalar ao fechar" "9.9.9" $assinatura @(
        "Clique 'Continuar sem atualizar', espere 'pronta' na faixa e feche a janela do Call.",
        "Espere uns 15 s antes do Enter."
    ) @(
        "fechando, nenhuma janela do instalador apareceu e o Call não abriu de novo"
    ) $true

    Test-Cenario "4. Instalar manualmente" "9.9.9" $assinatura @(
        "Na tela, clique 'Instalar manualmente'."
    ) @(
        "apareceu a janela do instalador com a barra de progresso, e o Call abriu de novo no fim"
    ) $true

    Test-Cenario "5. Instalador com assinatura errada" "" $quebrada @(
        "O app abre na tela 'Atualizando o Call' e o download termina com erro."
    ) @(
        "a tela disse 'A atualização falhou: ...' com 'Tentar de novo' e 'Continuar sem atualizar'"
    ) $false
} finally {
    if ($null -ne $backup) { [IO.File]::WriteAllText($config, $backup, (New-Object Text.UTF8Encoding $false)) }
}

if ($script:falhas -gt 0) {
    Write-Host "`n$($script:falhas) falha(s). Mande o $env:APPDATA\Call\log.txt (as linhas 'atualização:')." -ForegroundColor Red
    exit 1
}
Write-Host "`nAtualização silenciosa OK." -ForegroundColor Green
