# Funções comuns dos testes funcionais. Use com: . "$PSScriptRoot\comum.ps1"
# Espera que o script que importa defina $Api.

$script:falhas = 0

# Chama a API e devolve @{ Status; Body }. Não lança exceção em 4xx/5xx.
# O corpo vai e volta em UTF-8 (o PowerShell 5.1 erra os acentos se deixar por conta dele).
function Invoke-Api([string]$Method, [string]$Path, $Body = $null, [string]$Token = $null) {
    $req = [System.Net.HttpWebRequest]::Create("$Api$Path")
    $req.Method = $Method
    if ($Token) { $req.Headers.Add("Authorization", "Bearer $Token") }
    if ($null -ne $Body) {
        $bytes = [System.Text.Encoding]::UTF8.GetBytes(($Body | ConvertTo-Json -Compress -Depth 5))
        $req.ContentType = "application/json; charset=utf-8"
        $stream = $req.GetRequestStream()
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Close()
    }
    try { $res = $req.GetResponse() } catch [System.Net.WebException] {
        $res = $_.Exception.Response
        if ($null -eq $res) { throw "API fora do ar em $Api. Rode: cargo run -p call-server" }
    }
    $reader = New-Object System.IO.StreamReader($res.GetResponseStream(), [System.Text.Encoding]::UTF8)
    $text = $reader.ReadToEnd()
    $reader.Close()
    $status = [int]$res.StatusCode
    $res.Close()
    $parsed = $null
    if ($text) { try { $parsed = $text | ConvertFrom-Json } catch { $parsed = $text } }
    return @{ Status = $status; Body = $parsed }
}

function Test-Step([string]$Name, [bool]$Ok, [string]$Detail = "") {
    if ($Ok) {
        Write-Host "  OK      $Name" -ForegroundColor Green
    } else {
        $script:falhas++
        Write-Host "  FALHOU  $Name $Detail" -ForegroundColor Red
    }
}

# O login (privado) de um robô: o nome público com ".l" no fim.
function Get-LoginName([string]$Name) { "$Name.l" }

# Com o cadastro fechado (SIGNUP_CODE no servidor), o código vem de $env:CALL_INVITE_CODE.
# `$Name` é o nome público; o login é o de Get-LoginName.
function New-User([string]$Name) {
    $body = @{ login = (Get-LoginName $Name); username = $Name; display_name = $Name; password = "senha-forte-1" }
    if ($env:CALL_INVITE_CODE) { $body.invite_code = $env:CALL_INVITE_CODE }
    $r = Invoke-Api POST "/auth/register" $body
    Test-Step "cadastra $Name" ($r.Status -eq 201) "(status $($r.Status))"
    return $r.Body.access_token
}

# Gera um convite de 7 dias e sem limite de entradas (o dono ou um moderador) e devolve o código.
function New-Invite([string]$GuildId, [string]$Token) {
    $r = Invoke-Api POST "/guilds/$GuildId/invites" @{ expires_in = "7d" } $Token
    if ($r.Status -ne 201) { throw "não consegui gerar o convite (status $($r.Status))" }
    return $r.Body.code
}

# --- WebSocket -------------------------------------------------------------------------------
# ClientWebSocket do .NET. Um ReceiveAsync cancelado derruba o socket no .NET Framework, então
# a leitura com prazo espera a tarefa pendente sem cancelá-la e a guarda para a próxima leitura.

function Open-Ws([string]$Ticket) {
    $ws = New-Object System.Net.WebSockets.ClientWebSocket
    $uri = [Uri]("$($Api -replace '^http', 'ws')/ws?ticket=$Ticket")
    $ws.ConnectAsync($uri, [Threading.CancellationToken]::None).Wait()
    return @{ Socket = $ws; Pending = $null; Buffer = New-Object byte[] 65536 }
}

# Pede um ticket com o access token e conecta.
function Connect-Ws([string]$Token) {
    $ticket = (Invoke-Api POST "/ws/ticket" $null $Token).Body.ticket
    return Open-Ws $ticket
}

function Send-Ws($Client, $Event) {
    $bytes = [System.Text.Encoding]::UTF8.GetBytes(($Event | ConvertTo-Json -Compress -Depth 5))
    $segment = [System.ArraySegment[byte]]::new($bytes)
    $Client.Socket.SendAsync($segment, "Text", $true, [Threading.CancellationToken]::None).Wait()
}

# Próximo evento, ou $null se nada chegar no prazo ou a conexão fechar.
function Receive-Ws($Client, [int]$TimeoutMs = 3000) {
    $text = New-Object System.Text.StringBuilder
    while ($true) {
        if ($null -eq $Client.Pending) {
            $segment = [System.ArraySegment[byte]]::new($Client.Buffer)
            $Client.Pending = $Client.Socket.ReceiveAsync($segment, [Threading.CancellationToken]::None)
        }
        if (-not $Client.Pending.Wait($TimeoutMs)) { return $null }
        $result = $Client.Pending.Result
        $Client.Pending = $null
        if ($result.MessageType -eq "Close") { return $null }
        [void]$text.Append([System.Text.Encoding]::UTF8.GetString($Client.Buffer, 0, $result.Count))
        if ($result.EndOfMessage) { return $text.ToString() | ConvertFrom-Json }
    }
}

# Próximo evento do tipo $Type, pulando os outros.
function Receive-WsOf($Client, [string]$Type, [int]$TimeoutMs = 3000) {
    while ($true) {
        $event = Receive-Ws $Client $TimeoutMs
        if ($null -eq $event -or $event.t -eq $Type) { return $event }
    }
}

# O servidor derruba a conexão que passa 60 s sem mensagem do client. Quem fica conectado
# enquanto a pessoa responde às perguntas do teste manda HEARTBEAT a cada 20 s, numa thread do
# .NET. As respostas (HEARTBEAT_ACK) chegam no Receive-Ws: use quem pula os outros eventos.
if (-not ("WsKeepAlive" -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Net.WebSockets;
using System.Text;
using System.Threading;
public static class WsKeepAlive {
    public static Timer Start(ClientWebSocket ws, int ms) {
        return new Timer(_ => {
            try {
                lock (ws) {
                    if (ws.State != WebSocketState.Open) return;
                    var bytes = Encoding.UTF8.GetBytes("{\"t\":\"HEARTBEAT\"}");
                    ws.SendAsync(new ArraySegment<byte>(bytes), WebSocketMessageType.Text, true,
                        CancellationToken.None).Wait();
                }
            } catch { }
        }, null, ms, ms);
    }
}
"@
}

function Start-KeepAlive($Client) {
    $Client.KeepAlive = [WsKeepAlive]::Start($Client.Socket, 20000)
}

# Fecha do lado do client sem esperar a resposta. Se o servidor já fechou, não há o que fechar.
function Close-Ws($Client) {
    if ($Client.KeepAlive) { $Client.KeepAlive.Dispose() }
    if ($Client.Socket.State -ne "Open") { return }
    try {
        $Client.Socket.CloseOutputAsync("NormalClosure", "tchau", [Threading.CancellationToken]::None).Wait()
    } catch {
        # Fechou entre a checagem e o pedido: o resultado é o mesmo.
    }
}
