# Teste da etapa 4d: instalador do Windows (a atualização automática é testada na 5b).
#
# Uso:
#   powershell -ExecutionPolicy Bypass -File scripts\teste-instalador.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\teste-instalador.ps1 -Sandbox
#
# Precisa do cargo-packager (`cargo install cargo-packager --locked`). Gera o instalador,
# abre-o e pergunta o que você viu. Com -Sandbox, instala num Windows Sandbox (uma máquina
# limpa e descartável, sem GPU e com microfone), que precisa do recurso
# Containers-DisposableClientVM ligado.

param([switch]$Sandbox)

$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"

if (-not (Get-Command cargo-packager -ErrorAction SilentlyContinue)) {
    throw "falta o cargo-packager: cargo install cargo-packager --locked"
}
Push-Location "$PSScriptRoot\.."
try {
    Write-Host "Gerando o instalador (build de release; a primeira vez demora)..."
    cargo packager --release -p call-desktop
    if ($LASTEXITCODE -ne 0) { throw "o instalador não foi gerado" }
    $target = (cargo metadata -q --format-version 1 --no-deps | ConvertFrom-Json).target_directory
    $setup = Get-ChildItem "$target\release" -Filter "*-setup.exe" | Sort-Object LastWriteTime | Select-Object -Last 1
} finally {
    Pop-Location
}
Write-Host "Instalador: $($setup.FullName) ($([int]($setup.Length / 1MB)) MB)"
Test-Step "o instalador foi gerado" ($null -ne $setup)

Write-Host ""
Write-Host "1. O instalador vai abrir. Instale com as opções padrão (não pede administrador)." -ForegroundColor Cyan
if ($Sandbox) {
    $pasta = Join-Path $env:TEMP "call-sandbox"
    New-Item -ItemType Directory -Force $pasta | Out-Null
    Copy-Item $setup.FullName $pasta -Force
    $dentro = "C:\Users\WDAGUtilityAccount\Desktop\instalador"
    $wsb = Join-Path $pasta "call.wsb"
    # Sem GPU, o app desenha por software: testa também um PC sem placa de vídeo.
    @"
<Configuration>
  <VGpu>Disable</VGpu>
  <AudioInput>Enable</AudioInput>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>$pasta</HostFolder>
      <SandboxFolder>$dentro</SandboxFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
  </MappedFolders>
  <LogonCommand><Command>$dentro\$($setup.Name)</Command></LogonCommand>
</Configuration>
"@ | Set-Content -Encoding utf8 $wsb
    Start-Process $wsb
    Write-Host "   O Sandbox abre e roda o instalador sozinho. Os testes abaixo são dentro dele."
    Read-Host "   Aperte Enter depois de instalar"
} else {
    Start-Process $setup.FullName -Wait
}

$itens = @(
    "o instalador e o atalho do Menu Iniciar mostram o ícone do Call (o 'C' com o ponto verde)",
    "o app abre pelo atalho, sem janela de console, com o ícone na barra de tarefas",
    "dá para entrar, abrir um servidor e falar no canal de voz",
    "nas configurações de Áudio, escolher um microfone e uma tecla de Push-to-Talk, fechar e abrir o app: ele abre logado e com as mesmas escolhas",
    "o app aparece em 'Aplicativos instalados' do Windows e desinstala por lá"
)
foreach ($item in $itens) {
    $resposta = Read-Host "Confere: $($item)? (s/n)"
    Test-Step $item ($resposta -eq "s")
}

if ($script:falhas -gt 0) { Write-Host "`n$($script:falhas) falha(s)." -ForegroundColor Red; exit 1 }
Write-Host "`nEtapa 4d (instalador) OK." -ForegroundColor Green
