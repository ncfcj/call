# Teste da issue 03 de novidades-da-versao: o modal de novidades depois de atualizar.
#
# Finge uma atualização: troca a versão vista (seen) no %APPDATA%\Call\config.txt por uma
# anterior e abre o app. No fim, devolve o config.txt como estava.
#
# Uso (com a API rodando; por padrão a de produção):
#   powershell -ExecutionPolicy Bypass -File scripts\teste-desktop-novidades.ps1

param([string]$Api = "https://call-70hr.onrender.com")

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

$config = Join-Path $env:APPDATA "Call\config.txt"
$copia = "$config.antes-do-teste"
$existia = Test-Path $config
if ($existia) { Copy-Item $config $copia -Force }

function Set-Vista([string]$versao) {
    $linhas = @()
    if (Test-Path $config) { $linhas = @(Get-Content $config -Encoding UTF8 | Where-Object { $_ -notlike "seen=*" }) }
    $linhas += "seen=$versao"
    New-Item -ItemType Directory -Force (Split-Path $config) | Out-Null
    Set-Content $config $linhas -Encoding UTF8
}

try {
    Write-Host "Compilando o app..."
    cargo build -q -p call-desktop
    if ($LASTEXITCODE -ne 0) { throw "o app não compilou" }
    $env:CALL_API_URL = $Api

    Set-Vista "0.0.1"
    Write-Host ""
    Write-Host "1ª abertura: o app vai abrir. Confira e feche a janela." -ForegroundColor Cyan
    Write-Host "  1. Quando o app principal abre (não na tela de conexão nem no login), o modal 'Novidades da versão <a atual>' aparece por cima, com o app escurecido de leve atrás e os itens da seção dela no CHANGELOG.md."
    Write-Host "  2. 'Changelog completo' abre no navegador a página da release (github.com/ncfcj/call/releases/tag/v<versão>)."
    Write-Host "  3. 'Ok', Esc ou um clique fora fecha o modal."
    Write-Host "  4. Na engrenagem, aba Sobre, 'Novidades desta versão' abre o mesmo modal."
    cargo run -q -p call-desktop
    $itens = @(
        "o modal abriu sozinho por cima do app principal, com as novidades desta versão",
        "'Changelog completo' abriu a página da release no navegador",
        "'Ok', Esc e o clique fora fecharam o modal",
        "'Novidades desta versão', na aba Sobre, abriu o mesmo modal"
    )
    foreach ($item in $itens) {
        $resposta = Read-Host "Confere: $($item)? (s/n)"
        Test-Step $item ($resposta -eq "s")
    }

    Write-Host ""
    Write-Host "2ª abertura: o modal NÃO deve aparecer. Confira e feche a janela." -ForegroundColor Cyan
    cargo run -q -p call-desktop
    $resposta = Read-Host "Confere: na segunda abertura o modal não apareceu? (s/n)"
    Test-Step "o modal aparece uma vez só por versão" ($resposta -eq "s")
} finally {
    if ($existia) { Move-Item $copia $config -Force } else { Remove-Item $config -ErrorAction SilentlyContinue }
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nModal de novidades (issue 03) OK." -ForegroundColor Green
