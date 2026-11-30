# Teste da issue 01 de novidades-da-versao: a extração das novidades do CHANGELOG.md.
#
# Uso:
#   powershell -ExecutionPolicy Bypass -File scripts\teste-notas-da-versao.ps1

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

function Get-Notas([string]$versao, [string]$arquivo = (Join-Path $PSScriptRoot "..\CHANGELOG.md")) {
    # A falha esperada escreve no stderr; com "Stop", o PowerShell 5.1 a trataria como erro fatal.
    $ErrorActionPreference = "Continue"
    $saida = & powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\notas-da-versao.ps1" -Versao $versao -Arquivo $arquivo 2>$null
    [pscustomobject]@{ Ok = ($LASTEXITCODE -eq 0); Texto = ($saida -join "`n") }
}

$versao = (Select-String -Path "$PSScriptRoot\..\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$atual = Get-Notas $versao
Test-Step "o CHANGELOG.md tem as novidades da versão do Cargo.toml ($versao)" $atual.Ok
Test-Step "a tag com 'v' na frente acha a mesma seção" ((Get-Notas "v$versao").Texto -eq $atual.Texto)
Test-Step "uma versão sem seção falha" (-not (Get-Notas "9.9.9").Ok)

$tmp = New-TemporaryFile
try {
    Set-Content $tmp -Encoding UTF8 -Value @("## 1.0.0", "", "- um", "- dois", "", "## 0.9.0", "", "- antigo")
    $r = Get-Notas "1.0.0" $tmp
    Test-Step "pega só a seção pedida, sem a seguinte" ($r.Ok -and $r.Texto -eq "- um`n- dois")
    Set-Content $tmp -Encoding UTF8 -Value (@("## 1.0.0") + (1..6 | ForEach-Object { "- item $_" }))
    Test-Step "mais de 5 itens falha" (-not (Get-Notas "1.0.0" $tmp).Ok)
    Set-Content $tmp -Encoding UTF8 -Value @("## 1.0.0", "- um", "  continuação")
    Test-Step "linha que não é item falha" (-not (Get-Notas "1.0.0" $tmp).Ok)
    Set-Content $tmp -Encoding UTF8 -Value @("## 1.0.0", "", "## 0.9.0", "- antigo")
    Test-Step "seção vazia falha" (-not (Get-Notas "1.0.0" $tmp).Ok)
} finally {
    Remove-Item $tmp
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nNovidades da versão (issue 01) OK." -ForegroundColor Green
