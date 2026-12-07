# Investigação do cancelamento de ruído (issue 01 de .scratch/cancelamento-de-ruido): passa
# gravações fixas pelo RNNoise e pelo DeepFilterNet, fora da chamada, e imprime CPU, atraso e
# qualidade de cada um.
#
# Uso (não mexa no PC enquanto mede, para o tempo de CPU não oscilar):
#   powershell -ExecutionPolicy Bypass -File scripts\medir-ruido.ps1
#
# Na primeira vez, gera as amostras com as vozes do Windows: voz.wav (a fala limpa, Maria pt-BR)
# e ruido-vozes.wav (outra pessoa falando atrás, David en-US). Para medir com a sua voz, grave
# um WAV de 48 kHz e troque o tools\medir-ruido\amostras\voz.wav. Qualquer ruido-*.wav na pasta
# vira mais um cenário (teclado, latido ou louça de verdade, por exemplo).
#
# As saídas ficam em tools\medir-ruido\amostras\saida, para ouvir e comparar.

$ErrorActionPreference = "Stop"
$raiz = Split-Path $PSScriptRoot -Parent
$ferramenta = Join-Path $raiz "tools\medir-ruido"
$amostras = Join-Path $ferramenta "amostras"
New-Item -ItemType Directory -Force $amostras | Out-Null

Add-Type -AssemblyName System.Speech
function New-Fala([string]$arquivo, [string]$voz, [string]$texto) {
    if (Test-Path $arquivo) { return }
    $s = New-Object System.Speech.Synthesis.SpeechSynthesizer
    $s.SelectVoice($voz)
    $formato = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(48000,
        [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen,
        [System.Speech.AudioFormat.AudioChannel]::Mono)
    $s.SetOutputToWaveFile($arquivo, $formato)
    $s.Speak($texto)
    $s.Dispose()
    Write-Host "Gerado: $arquivo"
}

New-Fala (Join-Path $amostras "voz.wav") "Microsoft Maria Desktop" (
    "Oi, pessoal. Hoje a gente vai revisar o que ficou pendente da semana passada. " +
    "Primeiro, o instalador novo já está pronto e foi testado em três computadores. " +
    "Depois, falta decidir o padrão do cancelamento de ruído. Alguém tem alguma pergunta? " +
    "Se não tiver, eu passo para o próximo item da lista.")
New-Fala (Join-Path $amostras "ruido-vozes.wav") "Microsoft David Desktop" (
    "Did you see the game last night? I think the second half was much better than the first. " +
    "Anyway, I have to pick up the kids at five, so I will leave a little early today.")

if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $HOME ".cargo-target\medir-ruido" }
cargo run --release --quiet --manifest-path (Join-Path $ferramenta "Cargo.toml") -- $amostras
if ($LASTEXITCODE -ne 0) { throw "a medição falhou" }
