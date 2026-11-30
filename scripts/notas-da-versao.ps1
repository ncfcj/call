# As novidades de uma versão, tiradas do CHANGELOG.md: a lista "- item" da seção "## <versão>".
# Usado pelo release.yml no latest.json e no texto da release.
#
# Uso:
#   powershell -ExecutionPolicy Bypass -File scripts\notas-da-versao.ps1 -Versao 0.1.5
#
# Falha (exit 1) sem a seção, com ela vazia, com mais de 5 itens ou com uma linha que não é
# item: o changelog é curto de propósito.

param(
    [Parameter(Mandatory)][string]$Versao,
    [string]$Arquivo
)

$ErrorActionPreference = "Stop"
# No PowerShell 5.1, o $PSScriptRoot ainda está vazio no valor padrão de um parâmetro.
if (-not $Arquivo) { $Arquivo = Join-Path $PSScriptRoot "..\CHANGELOG.md" }
$Versao = $Versao.TrimStart("v")
$linhas = Get-Content $Arquivo -Encoding UTF8
$inicio = [Array]::IndexOf($linhas, "## $Versao")
if ($inicio -lt 0) {
    [Console]::Error.WriteLine("CHANGELOG.md não tem a seção '## $Versao'.")
    exit 1
}
$itens = @()
foreach ($linha in $linhas[($inicio + 1)..($linhas.Count - 1)]) {
    if ($linha.StartsWith("## ")) { break }
    if ($linha.Trim() -eq "") { continue }
    if (-not $linha.StartsWith("- ")) {
        [Console]::Error.WriteLine("Na seção $Versao, cada linha é um item '- ...': '$linha'.")
        exit 1
    }
    $itens += $linha
}
if ($itens.Count -eq 0 -or $itens.Count -gt 5) {
    [Console]::Error.WriteLine("A seção $Versao precisa de 1 a 5 itens; tem $($itens.Count).")
    exit 1
}
$itens -join "`n"
# Sem isto o $LASTEXITCODE de quem chama fica vazio, e o release.yml o trata como falha.
exit 0
