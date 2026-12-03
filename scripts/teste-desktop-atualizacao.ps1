# Teste da issue 02 de novidades-da-versao: a tela de atualização na abertura, com as novidades.
#
# Um servidor local serve um latest.json falso (versão 9.9.9, com novidades) e o app aponta para
# ele pelo CALL_UPDATE_URL. O instalador não existe, então a atualização falha de propósito: dá
# para ver a tela, o erro, o "Continuar sem atualizar" e o "Ver novidades" da faixa.
#
# Uso (com a API rodando; por padrão a de produção):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-atualizacao.ps1

param([string]$Api = "https://call-70hr.onrender.com", [int]$Porta = 8765)

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$base = "http://localhost:$Porta/"
$json = @{
    version   = "v9.9.9"
    pub_date  = "2026-12-01T00:00:00Z"
    url       = "${base}nao-existe-setup.exe"
    signature = "teste"
    format    = "nsis"
    notes     = "- Primeira novidade de teste.`n- Segunda novidade, um pouco mais comprida, para ver a quebra de linha."
} | ConvertTo-Json
$servidor = Start-Job -ArgumentList $base, $json -ScriptBlock {
    param($base, $json)
    $listener = New-Object System.Net.HttpListener
    $listener.Prefixes.Add($base)
    $listener.Start()
    while ($true) {
        # Espera em fatias: um GetContext() bloqueado não deixa o Stop-Job parar o job.
        $pedido = $listener.GetContextAsync()
        while (-not $pedido.Wait(200)) {}
        $ctx = $pedido.Result
        if ($ctx.Request.Url.AbsolutePath -eq "/latest.json") {
            $bytes = [System.Text.Encoding]::UTF8.GetBytes($json)
            $ctx.Response.ContentType = "application/json"
            $ctx.Response.OutputStream.Write($bytes, 0, $bytes.Length)
        } else {
            $ctx.Response.StatusCode = 404
        }
        $ctx.Response.Close()
    }
}

try {
    Write-Host "Compilando o app..."
    cargo build -q -p call-desktop
    if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }
    Write-Host ""
    Write-Host "O app vai abrir. Confira e feche a janela para responder." -ForegroundColor Cyan
    Write-Host "  1. Abre a tela 'Atualizando o Call', com 'Versão <a atual> → v9.9.9' e as duas novidades."
    Write-Host "  2. Logo depois, mostra que a atualização falhou, com 'Tentar de novo' e 'Continuar sem atualizar'."
    Write-Host "  3. 'Continuar sem atualizar' leva ao app, com a faixa 'A versão v9.9.9 ... está disponível' no topo."
    Write-Host "  4. 'Ver novidades' na faixa abre a lista; 'Ok', Esc ou um clique fora fecha."
    $env:CALL_API_URL = $Api
    $env:CALL_UPDATE_URL = "${base}latest.json"
    cargo run -q -p call-desktop
} finally {
    Remove-Item Env:CALL_UPDATE_URL -ErrorAction SilentlyContinue
    Stop-Job $servidor; Remove-Job $servidor
}

$itens = @(
    "a tela de atualização mostrou a versão nova e as duas novidades",
    "a falha mostrou o erro com 'Tentar de novo' e 'Continuar sem atualizar'",
    "'Continuar sem atualizar' levou ao app com a faixa no topo",
    "'Ver novidades' abriu a lista, e 'Ok', Esc e o clique fora a fecharam"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nTela de atualização (issue 02) OK." -ForegroundColor Green
