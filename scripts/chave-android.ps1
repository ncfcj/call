# Cria a chave que assina o app Android e a guarda nos segredos do GitHub. Rode UMA vez.
#
# Uso:
#   powershell -ExecutionPolicy Bypass -File scripts\chave-android.ps1
#
# Sem esta chave ninguém atualiza o app, só desinstalando. Copie a pasta que ele cria para um
# lugar seu fora deste PC (um pendrive, um cofre de senhas). Ela não pode ir para o repositório,
# que é público, nem para um chat.

param(
    [string]$Pasta = (Join-Path ([Environment]::GetFolderPath("MyDocuments")) "Chave do Call Android"),
    [string]$Repo = "ncfcj/call",
    # Só cria a chave, sem mexer no GitHub.
    [switch]$SoCriar
)

$ErrorActionPreference = "Stop"
$chave = Join-Path $Pasta "call-android.p12"
$senhaTxt = Join-Path $Pasta "senha.txt"

function Rodar([string]$programa, [string[]]$argumentos) {
    # O openssl escreve o andamento no stderr, que o PowerShell 5.1 trataria como erro.
    $ErrorActionPreference = "Continue"
    & $programa @argumentos 2>&1 | ForEach-Object { "$_" } | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "$programa falhou ($LASTEXITCODE)" }
}

if (Test-Path $chave) {
    Write-Host "A chave já existe em $Pasta. Vou usar a mesma."
} else {
    $openssl = (Get-Command openssl -ErrorAction SilentlyContinue).Source
    if (-not $openssl) {
        # O Git para Windows traz um.
        $git = (Get-Command git -ErrorAction SilentlyContinue).Source
        if ($git) {
            $raiz = Split-Path (Split-Path $git)
            $openssl = @("usr\bin\openssl.exe", "mingw64\bin\openssl.exe", "..\usr\bin\openssl.exe") |
                ForEach-Object { Join-Path $raiz $_ } | Where-Object { Test-Path $_ } | Select-Object -First 1
        }
    }
    if (-not $openssl) { throw "Não achei o openssl, que vem com o Git para Windows." }

    New-Item -ItemType Directory -Force $Pasta | Out-Null
    $bytes = New-Object byte[] 24
    $sorteio = [Security.Cryptography.RandomNumberGenerator]::Create()
    $sorteio.GetBytes($bytes)
    $senha = [Convert]::ToBase64String($bytes) -replace '[+/=]', 'x'
    [IO.File]::WriteAllText($senhaTxt, $senha)

    $privada = Join-Path $Pasta "privada.pem"
    $certificado = Join-Path $Pasta "certificado.pem"
    try {
        # 30 anos: o Android não aceita atualização assinada com um certificado vencido na criação.
        Rodar $openssl @("req", "-x509", "-newkey", "rsa:4096", "-sha256", "-days", "10950", "-nodes",
            "-keyout", $privada, "-out", $certificado, "-subj", "/CN=Call")
        Rodar $openssl @("pkcs12", "-export", "-inkey", $privada, "-in", $certificado, "-name", "call",
            "-out", $chave, "-passout", "file:$senhaTxt")
    } finally {
        Remove-Item $privada, $certificado -ErrorAction SilentlyContinue
    }
    Write-Host "Chave criada em $Pasta."
}

$base64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes($chave))
$senha = [IO.File]::ReadAllText($senhaTxt).Trim()
if (-not $SoCriar) {
    $pronto = $false
    if (Get-Command gh -ErrorAction SilentlyContinue) {
        $ErrorActionPreference = "Continue"
        $base64 | gh secret set ANDROID_CHAVE --repo $Repo
        $primeiro = $LASTEXITCODE
        $senha | gh secret set ANDROID_CHAVE_SENHA --repo $Repo
        $pronto = $primeiro -eq 0 -and $LASTEXITCODE -eq 0
        $ErrorActionPreference = "Stop"
    }
    if ($pronto) {
        Write-Host "Segredos gravados no GitHub."
    } else {
        # Sem o gh (ou sem entrar nele), os segredos vão pela página, pela área de transferência.
        $pagina = "https://github.com/$Repo/settings/secrets/actions/new"
        Start-Process $pagina
        Set-Clipboard $base64
        Read-Host "Na página que abriu, crie o segredo ANDROID_CHAVE e cole o valor (já copiado). Depois, Enter"
        Set-Clipboard $senha
        Start-Process $pagina
        Read-Host "Agora o segredo ANDROID_CHAVE_SENHA, com o novo valor copiado. Depois, Enter"
        Set-Clipboard " "
    }
}
Write-Host "Guarde uma cópia da pasta '$Pasta' fora deste PC. Sem ela, ninguém atualiza o app."
