# 9. Comunicação entre o WSL e o Windows

Leia para: expor um serviço do WSL, porta que abre num lugar e não em outro, UDP que não chega, DNS que
falha, firewall.

## 9.1 Comece por três perguntas

1. **Qual o modo de rede?** `wslinfo --networking-mode`.
2. **De onde vem a conexão?** Do próprio Linux, do Windows da mesma máquina, da rede de casa ou da
   internet. São quatro caminhos diferentes, e funcionar num não prova o outro.
3. **TCP ou UDP?** Várias pontes do WSL só levam TCP.

## 9.2 Os modos

| Modo | Como é | Bom | Ruim |
|---|---|---|---|
| `NAT` (padrão) | A VM tem rede própria atrás do Windows | Isolado, compatível | IP muda; rede de casa não alcança; UDP de fora não entra |
| `mirrored` | As placas do Windows aparecem dentro da VM | Rede de casa alcança direto; UDP; IPv6; multicast; VPN | Portas divididas com o Windows; casos especiais |
| `consomme` (antes `virtioproxy`) | Um processo do Windows refaz as conexões em nome do Linux | Passa onde o NAT quebra | Menos desempenho e mais surpresas |
| `none` | Sem rede | Isolamento | |
| `bridged` | Placa ligada à rede | | Descontinuado: não use |

[Microsoft: wsl-config, networking] Se o NAT falha ao subir, o WSL cai sozinho no `consomme`: por isso
a pergunta 1 vem primeiro.

**Para servidor, use `mirrored`** (Windows 11 22H2 ou mais novo). Ele dispensa `portproxy`, aceita UDP e
não depende do IP da VM.

## 9.3 Quem alcança quem

| De → para | NAT | mirrored |
|---|---|---|
| Windows → serviço no Linux | `localhost`, **só TCP**, por um relé | `127.0.0.1`, TCP e UDP |
| Linux → serviço no Windows | IP do *gateway* padrão (`ip route show default`) | `127.0.0.1` |
| Rede de casa → Linux | Só com `netsh portproxy`, **só TCP**, e refeito quando o IP muda | Direto no IP do Windows, se os firewalls deixarem |
| Linux → internet | NAT do Windows | Direto pela placa |
| Windows → Linux pelo **IP de rede do próprio PC** | Não | Só com `hostAddressLoopback=true`, em `[experimental]` |

- No modo espelhado, o `127.0.0.1` atravessa, o `::1` **não**. Programa que tenta IPv6 primeiro em
  `localhost` pode falhar ou demorar. Use `127.0.0.1` escrito.
- A última linha engana muito: testar o próprio servidor pelo IP de rede, **a partir dele mesmo**, pode
  falhar com tudo certo. Teste de outro aparelho.

### Portas divididas no modo espelhado

Linux e Windows usam o mesmo endereço, então disputam as mesmas portas. O WSL intercepta o `bind()` e
reserva a porta no Windows. Se o Windows já a usa, o `bind` do Linux falha com "address already in use",
sem nada em `ss`. Procure do outro lado:

```powershell
Get-NetTCPConnection -LocalPort 3000 -State Listen | Select-Object LocalAddress, OwningProcess
Get-NetUDPEndpoint -LocalPort 7000 | Select-Object LocalAddress, OwningProcess
netsh int ipv4 show excludedportrange protocol=tcp
```

Algumas portas nunca são entregues ao Linux, por serem do Windows: UDP 68 e TCP 135, 1900, 2869, 3702,
5004, 5357 e 5358. [Microsoft: troubleshooting] `ignoredPorts`, em `[experimental]`, permite ao Linux usar uma porta ocupada no
Windows, mas ela só vale dentro do Linux.

## 9.4 Os dois firewalls

Um pacote da rede de casa até um contêiner, no modo espelhado:

```
roteador → placa → Firewall do Windows → Firewall do Hyper-V → VM
        → netfilter (DNAT do Docker) → bridge → contêiner → programa
```

São **dois** filtros do lado do Windows. O do Hyper-V fica ligado por padrão no Windows 11 22H2+ com WSL
2.0.9+ e barra a entrada de fora. [Microsoft: Hyper-V firewall] Abrir só o Firewall do Windows é o
motivo mais comum de "a porta está aberta e não chega".

```powershell
# PowerShell como administrador. Troque nome, protocolo e porta.
$wsl = '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}'   # identificador público e fixo do WSL
Get-NetFirewallHyperVVMSetting -PolicyStore ActiveStore -Name $wsl
Get-NetFirewallHyperVRule -VMCreatorId $wsl

New-NetFirewallRule -DisplayName 'Midia UDP' -Direction Inbound -Action Allow `
  -Protocol UDP -LocalPort 7000
New-NetFirewallHyperVRule -Name 'Midia-UDP' -DisplayName 'Midia UDP' -Direction Inbound `
  -Action Allow -VMCreatorId $wsl -Protocol UDP -LocalPorts 7000
```

- Prefira regra por porta. `DefaultInboundAction Allow` para a VM inteira expõe tudo, inclusive o que
  você subir no futuro.
- Sem `-Profile`, a regra vale em qualquer rede. Com `-Profile Private`, ela é ignorada se o Windows
  marcou a rede como **Pública**, que é o mais fechado e comum em servidor. Veja `Get-NetConnectionProfile`.
- Limite a origem em portas de administração. O nome muda: `-RemoteAddress` no Firewall do Windows e
  `-RemoteAddresses` no do Hyper-V, com a faixa escrita (ex.: `192.168.X.0/24`).
- Desfazer: `Remove-NetFirewallRule` e `Remove-NetFirewallHyperVRule`.

## 9.5 Docker dentro do WSL

- Contêiner publica em `0.0.0.0` do Linux, o modo espelhado leva ao Windows, os firewalls decidem.
- Do **Windows** para uma porta publicada, no modo espelhado, a conexão costuma depender do
  `userland-proxy` do Docker. Desligá-lo por "desempenho" já quebrou isso. [relato: moby #48075, #48514]
  Meça antes de culpá-lo e teste os quatro caminhos depois de mexer.
- O WSL ajusta `rp_filter`, `accept_local`, `route_localnet` e outros valores para o modo espelhado
  funcionar. Não os mude por receita de "endurecimento": sem eles, a ponte cai.
- O MTU do Docker é 1500. Numa VPN com MTU menor, pacotes grandes somem: páginas pequenas abrem e as
  grandes travam. Ajuste `mtu` na rede do compose.

## 9.6 DNS

Com `dnsTunneling=true` (padrão), a pergunta de DNS não vira pacote: ela passa por um canal da VM e o
**Windows** responde, usando a VPN e as regras dele. O `/etc/resolv.conf` mostra `10.255.255.254`.
[Microsoft: networking]

- Falhou só no Linux: veja se alguém desligou `generateResolvConf` ou escreveu o `resolv.conf` à mão.
- Falhou nos dois: o problema é do Windows ou da rede.
- `autoProxy=true` copia o proxy do Windows para as variáveis do Linux. Serviços do systemd não as leem.

## 9.7 Roteiro: "a porta não responde"

Ande de dentro para fora e pare no primeiro que falhar.

| Passo | Onde | Comando | Falhou, então |
|---|---|---|---|
| 1 | Contêiner | `docker compose ps`, log do serviço | É o programa |
| 2 | Linux | `ss -tulpn \| grep PORTA` | Não escuta, ou só em `127.0.0.1` |
| 3 | Linux | `curl -v http://127.0.0.1:PORTA` | Docker ou filtro no Linux |
| 4 | Windows, mesma máquina | `Test-NetConnection 127.0.0.1 -Port PORTA` | Ponte do WSL: modo, porta ocupada, proxy |
| 5 | Outro aparelho da casa | `Test-NetConnection IP_DO_PC -Port PORTA` | Firewalls (os dois) ou perfil Público |
| 6 | Internet (celular no 4G) | O próprio serviço | Roteador, CGNAT, provedor |

Para **UDP**, `Test-NetConnection` não serve. Deixe `sudo tcpdump -ni any udp port PORTA -c 20` no Linux e
envie do outro PC:

```powershell
$u = New-Object System.Net.Sockets.UdpClient
$b = [Text.Encoding]::ASCII.GetBytes('teste-udp')
1..5 | ForEach-Object { $u.Send($b, $b.Length, 'IP_DO_SERVIDOR', PORTA) }
```

O PowerShell responde `9` mesmo que nada chegue: o que vale é o `tcpdump`.

- Nada aparece: parou no Windows ou antes dele.
- Aparece na placa e não na *bridge*: DNAT ou `DOCKER-USER`.
- Aparece na *bridge* e o programa não vê: `RcvbufErrors` **dentro do contêiner** (capítulo 6.1) ou escuta errada.
- Chega ao programa e a mídia falha: confira os endereços que o servidor **anuncia** aos clientes (ICE). Sem
  o IP da casa na lista, quem está em casa não acha o caminho.
- Entra e a resposta não chega: compare endereço de origem da resposta com o que o cliente chamou.

O passo 6 falhando **de dentro de casa** pelo endereço público pode ser só o roteador sem *NAT loopback*.
Teste pelo celular fora do Wi-Fi.

## 9.8 Escolher como publicar um serviço

| Preciso de | Use | Porque |
|---|---|---|
| Site ou API na internet | Túnel de saída (ex.: Cloudflare Tunnel) | Nenhuma porta aberta em casa; TLS pronto |
| Mídia UDP na internet | `mirrored` + porta no roteador + dois firewalls | Túnel HTTP não leva UDP comum |
| Só na rede de casa | `mirrored` + regras limitadas à faixa da casa | Simples |
| Só no próprio Windows | Publicar em `127.0.0.1` | Nada exposto |
| Administração de fora | VPN | Painel nunca na internet |

## 9.9 Conferência rápida

- [ ] Sei o modo **em uso**, não só o do arquivo?
- [ ] Testei de cada origem que importa, com o protocolo certo?
- [ ] Há regra nos dois firewalls, por porta, e com jeito de desfazer?
- [ ] Banco e painéis ficaram fora da rede?
- [ ] Repeti o teste depois de reiniciar o Windows?
