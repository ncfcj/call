# 8. Escalar o Call: retrato, primeiros limites e degraus

Lido no commit `c9838bf` (0.28.1), em 23/12/2026. **O código muda: confirme cada linha [código] antes de
decidir por ela.** Nada aqui é tarefa aprovada; é o mapa para quando a escala virar assunto.

Sumário: [retrato](#retrato) · [o que já ajuda](#o-que-já-está-certo) · [limites](#o-que-acaba-primeiro) ·
[exemplo com 2 mil pessoas](#exemplo-2-mil-pessoas) · [duas instâncias](#o-que-quebra-com-duas-instâncias) ·
[pontos de atenção](#pontos-de-atenção-no-código) · [degraus](#os-degraus) · [Redis](#redis-agora) · [não fazer](#o-que-não-fazer) · [medir antes](#o-que-medir-antes)

## Retrato

```mermaid
flowchart LR
    app["Apps<br/>desktop e Android"]
    tunel["cloudflared"]
    srv["call-server<br/>axum: REST, WebSocket,<br/>repasse da sinalização"]
    nx["Nexus<br/>SFU"]
    pg[("Postgres 17")]
    app -- "HTTPS e WebSocket" --> tunel --> srv
    srv -- "SQL, pool de 5" --> pg
    srv -- "sinalização (WS) e pedidos (HTTP assinado)" --> nx
    nx -- "avisos de entrou e saiu (HTTP assinado)" --> srv
    app -- "mídia, WebRTC sobre UDP, direto" --> nx
```

Um contêiner de cada, no mesmo PC, pelo Docker Compose no WSL. [código: `deploy/wsl/compose.yaml`]

| Peça | Papel | Estado |
|---|---|---|
| `call-server` | Controle: contas, permissões, chat, presença, token de voz | Banco, e **vários mapas em memória** |
| Nexus | Dados: repassa voz, tela e câmera | Salas em memória |
| Postgres | Verdade: contas, servidores, mensagens (prazo padrão de 30 dias) | Disco |

## O que já está certo

- **Mídia separada do chat**, com o token assinado pelo `server` sem consultar o Nexus. O corte está no
  lugar certo: recursos diferentes, falhas diferentes. [código: `routes/voice.rs`]
- **Grava antes de avisar.** Quem reconecta busca com `?after=<último id>`. O aviso pode se perder sem
  perder a mensagem, e por isso o barramento futuro pode ser simples. Sobra uma fresta (ponto 8 abaixo). [código, `07-websocket.md`]
- **Presença de voz com reconciliação:** avisos do Nexus mais conferência a cada 30 s. É o desenho certo
  para aviso que pode falhar. [código: `PRESENCE_CHECK`]
- **Fila limitada por conexão** (256) e desligamento do lento; evento serializado uma vez. [código: `ws/hub.rs`]
- **UUIDv7 gerado pelo `server`** e página por cursor: não dependem de sequência do banco.
- **Sala com teto de 10 pessoas** (`VOICE_MAX_PARTICIPANTS`): cada sala cabe com folga em um SFU, então
  escalar mídia é **espalhar salas**, sem cascata.
- **Deploy que confere a saúde e volta à imagem anterior** sozinho. Vale quando a versão nova **não** traz
  migração (ponto 1 abaixo).
- **Já se economiza banda:** a tela só vai a quem assiste, e voz abaixo do limiar ou no mudo não é enviada.
  [código: `desktop/src/nexus_voice.rs`, `frame_ready`]

## O que acaba primeiro

**1º: a subida da internet de casa.** Tudo que o Nexus envia sai por ela. [conta]

| Cena | Um falando | Todos enviando |
|---|---|---|
| Sala de voz com 3 | 0,4 Mbps | 1,3 Mbps |
| Sala de voz com 5 | 0,9 Mbps | 4,3 Mbps |
| Sala de voz com 10 | 1,9 Mbps | 19 Mbps |

| Tela | Por pessoa que assiste | Para 9 pessoas |
|---|---|---|
| 1080p60 | 6,2 Mbps | 56 Mbps |
| 1440p60 | 11 Mbps | 99 Mbps |
| 4K60 | ~25 Mbps | ~225 Mbps |

Voz a ~192 kbps mais cabeçalhos (~216 kbps por fluxo); a tela usa a medição de
`.scratch/atraso-da-tela/spec.md`. Espectadores 4K60 ao mesmo tempo: `subida útil × 0,7 ÷ 25`. **Uma pessoa
assistindo em 4K60 pesa mais que uma sala de voz cheia no pior caso.** A subida real da casa não está
anotada no repositório: sem ela, esta conta não fecha. Meça primeiro.

**2º: a máquina única.** Energia, internet, Windows Update, disco: qualquer um derruba tudo. Não é limite
de carga, é de **disponibilidade**, e costuma incomodar antes da carga.

**3º: a reconexão em massa** depois de um reinício (abaixo).

**Sem medida, então não suponha: quantos pacotes/s o Nexus aguenta.** Dez salas cheias, com todos enviando,
são ~45 mil pacotes/s de saída; uma tela 4K60 são ~2.600 por espectador. A referência do LiveKit (cap. 2) é
de outro programa, em 16 núcleos. Antes de contar com máquina maior, confira no repositório do Nexus como o
motor usa threads, e vigie a CPU **por thread**: uma thread cheia numa máquina de 16 núcleos aparece como ~6%.
Saídas, em ordem: enviar em lote (`sendmmsg`, GSO), dividir as salas por mais threads, vários Nexus.

**Longe:** volume de mensagens (30 dias de 10 mil por dia são 300 mil linhas) e número de WebSockets
parados. O pool de 5 conexões com 4 ms por pedido daria ~1.250 pedidos/s. Os 4 ms são suposição: meça.

## Exemplo: 2 mil pessoas

"E se forem 2 mil online, 300 em chamada e 40 assistindo a telas?" Números supostos: 30 salas de 10, com duas
pessoas falando em cada; dez consultas de 4 ms por app ao reconectar. [conta]

| Recurso | Conta | Resultado |
|---|---|---|
| Voz, saída | 30 × 2 × 9 × 0,216 | ~117 Mbps e 27 mil pacotes/s |
| Tela a 1080p60 | 40 × 6,2 | ~250 Mbps e ~26 mil pacotes/s |
| Tela a 4K60 | 40 × 24,9 | ~1.000 Mbps e ~104 mil pacotes/s |
| Consultas na volta de um reinício | 2.000 × 10 × 4 ms ÷ 5 conexões | ~16 s de fila; o pool desiste em 10 s |
| Presença na volta, 40 servidores de 50 | 40 × 50² ÷ 2 | 50 mil avisos |
| Presença na volta, **um** servidor de 2 mil | 2.000² ÷ 2 | 2 milhões de avisos |

Leitura: a **subida** acaba primeiro (~370 Mbps com tela em 1080p60, mais de 500 com 30% de folga); depois, a
volta de um reinício. A resolução das telas pesa mais que tudo, e o formato (muitos servidores pequenos ou um
gigante) decide se a presença importa. Uma segunda instância do `server` não alivia nenhum dos dois primeiros.

## O que quebra com duas instâncias

O `call-server` supõe **uma**; o próprio código avisa em `ws/hub.rs`, `limit.rs` e `voice_state.rs`. Subir
a segunda sem tratar isto **não dá erro**: as pessoas só deixam de receber coisas.

| Estado em memória | Sintoma com duas | Saída provável |
|---|---|---|
| `Hub`: conexões, inscrições | Mensagem só chega a quem está no mesmo nó | Barramento por servidor e por usuário |
| `Hub`: presença | "Offline" para metade | Presença no barramento, com prazo e dono |
| `Tickets` do WebSocket | 401 ao acaso: emitido em A, usado em B | Token assinado e curto; uso único em tabela, se exigido |
| `Limits` | O limite dobra | Aceitar, ou dividir pelo número de nós; Redis se virar abuso |
| `VoiceStates` e `Rooms` | Lista de voz e lotação erradas | Nexus como dono; instâncias leem dele |
| `Calls` e os temporizadores | Toca em um nó, atende em outro | Linha no banco com prazo, e um dono por conversa |
| Demais mapas do `AppState` | Varia | Percorrer `state.rs` inteiro |

Também: os avisos do Nexus chegam a **uma** instância e precisam ir às outras; a soma dos pools bate no
Postgres; o expurgo rodaria nas duas (inofensivo, porque apagar é idempotente).

## Pontos de atenção no código

Valem mesmo com uma instância. São deduções da leitura, **sem medição**, salvo indicação: reproduza antes de
corrigir.

1. **A volta automática do deploy falha se a versão nova trouxe migração.** O `sqlx` recusa subir quando o
   banco tem uma migração que a imagem não conhece. Se a nova migrar e falhar, a anterior também não sobe, e o
   `server` fica fora até alguém agir. **Reproduzido em 23/12/2026** com o binário da 0.28.1: "was previously
   applied but is missing in the resolved migrations", saída 1. Conserto: `set_ignore_missing(true)` no
   migrador, mais um teste da volta com migração nova. [código: `server/src/main.rs`, `deploy/wsl/atualizar.sh`]
2. **O sorteio da reconexão é estreito e some no teto.** `Backoff` soma de 0 a 25% à espera e depois corta
   em 30 s. Na primeira tentativa, todos voltam em uma janela de 250 ms; da sexta em diante, a conta dá
   exatamente 30 s para todos, sem sorteio. O sorteio cheio (cap. 6) conserta o teto, mas, com base de 1 s, a primeira onda ainda cabe em 1 s. Para reinício, sorteie a
   **primeira** espera numa janela de `clientes ÷ aberturas por segundo que o servidor aguenta`; o servidor
   pode mandá-la ao fechar. Cada volta custa também consultas: histórico, membros, amigos e conversas.
   [código: `crates/core/src/backoff.rs`]
3. **Presença custa o quadrado na volta.** Num servidor com N pessoas, reconectar todas gera
   ~N²/2 avisos de online: mil pessoas, 500 mil. Cada inscrição ainda percorre as conexões do servidor com
   a trava global do hub na mão. Se passar de 256 pendentes para alguém, o hub desliga a conexão, que
   reconecta e gera mais avisos: é um **laço que se sustenta**. Com dezenas de pessoas, não aparece. O N é o de
   **cada servidor do Call**, não o total online.
   [código: `subscribe`, `user_conns_in`, `drop_slow`]
4. **`send_to` percorre todas as conexões** para achar as de uma pessoa. Um índice por usuário resolve.
5. **Reiniciar o `server` tira todos da chamada por alguns segundos.** A sinalização passa por ele
   (`/nexus/rtc`), e o Nexus trata o fim desse WebSocket como saída da pessoa, mesmo com a mídia indo
   direto. O app entra de novo sozinho, mas cada deploy do chat interrompe a voz, o que esbarra na regra de
   a chamada não cair sozinha. Duas saídas: um caminho próprio da sinalização até o Nexus (o túnel já
   alcança o contêiner dele), ou o Nexus segurar a vaga por alguns segundos e aceitar a retomada. A
   segunda também cobre a queda do próprio túnel. [código: `routes/voice.rs` e a sinalização do Nexus]
6. **O `/health` responde 200 mesmo com o banco fora.** A verdade está no campo `database` do corpo. O deploy
   lê o corpo; um monitor ou balanceador que olhe só o código HTTP nunca verá a falha. Também não deve virar
   motivo de reinício automático. [código: `routes/health.rs`]
7. **O backup fica no mesmo PC** e a cópia fora de casa é manual, segundo o guia. O RPO é de até 24 h para
   o banco e, num incêndio ou roubo, o da última cópia levada para fora.
8. **O cursor `?after=` pode pular uma mensagem.** O id nasce antes do `INSERT` terminar; duas gravações
   quase juntas podem confirmar fora de ordem, e quem já viu o id maior não volta ao menor. Raro com uma
   instância; piora com duas, por causa dos relógios. Remédio barato: recarregar a partir de alguns segundos
   **antes** do último id e descartar repetidas. [código: `routes/messages.rs`]
9. **Enviar mensagem não é idempotente.** O pedido só leva o texto. Se a resposta se perder e o app repetir, a
   mensagem duplica. Antes de qualquer reenvio automático: id gerado pelo app, com índice único por autor.
   [código: `CreateMessageRequest`]
10. **Quem está numa rede que barra UDP.** Empresa, escola e hotel costumam barrar. Sem um caminho por TCP ou
    TURN em 443, essas pessoas ficam sem voz. A spec `midia-propria` prevê a reserva; confira se já existe e
    meça quantas entradas falham. O TURN soma banda: a mídia passa por ele e pelo SFU.

## Os degraus

Suba quando o gatilho acontecer, não antes. Os números são pontos de partida [julgamento]; troque pelos
medidos.

| # | Degrau | Gatilho | Custo |
|---|---|---|---|
| 0 | **Medir**: subida usada, conexões, p99 por rota, espera do pool | Já | Baixo |
| 1 | **Tirar risco barato**: volta do deploy com migração (ponto 1); cópia automática, cifrada, fora de casa; ensaio de restauração cronometrado; sorteio largo | Já | Baixo |
| 2 | **Gastar menos banda**: teto de resolução ou de taxa quando a subida aperta, camadas de qualidade. O dono já decidiu manter a máxima por padrão: leve os números a ele | Subida acima de 60% no pico | Médio |
| 3 | **Nexus fora de casa**, um nó em datacenter perto dos usuários, controle em casa | Subida acima de 70% mesmo após o 2, ou queixa de quem está longe | Médio; banda paga |
| 4 | **Vários Nexus, sala por nó**: registro com prazo, escolha na entrada, esvaziar antes de atualizar | Um nó acima de 60% de banda, ou de uma thread sua; deploy não pode cortar chamada | Médio |
| 5 | **`server` e banco fora de casa**, com PITR | A casa cai mais do que o SLO aceita | Médio, mensal |
| 6 | **Duas instâncias do `server`** com barramento | Deploy sem corte vira requisito, ou CPU acima de 60% depois de otimizar | Alto: a tabela acima inteira |
| 7 | **Postgres com reserva** e troca ensaiada | RTO de restauração maior que o aceito | Médio a alto |
| 8 | **Células por servidor** (guild) | O barramento ou o banco único não comportam | Muito alto |

Sobre a ordem:

- O 3 e o 4 vêm antes do 6 porque a mídia é a carga pesada **e** a parte mais fácil de espalhar: a chave
  (a sala) já existe. Falta trabalho no `server`, que hoje conhece **um** Nexus e repassa a sinalização: o
  repasse escolher o nó pela sala, a conferência de 30 s somar todos os nós **sem tratar nó mudo como sala
  vazia**, e cada aviso dizer de que nó veio. No 3, sinalização e avisos passam a cruzar a internet: exija TLS.
  [código: `server/src/nexus.rs`]
- O endereço de mídia de um nó aparece para os clientes. Fora de casa, some também a exposição do endereço
  residencial.
- O 5 não exige o 6. Uma instância só, num lugar com energia e rede melhores, já muda a disponibilidade.
- Para o 6, comece por `LISTEN/NOTIFY` se o volume for de dezenas a poucas centenas de avisos por segundo:
  não acrescenta peça. Passou disso, NATS básico. Os dois perdem avisos; ponha a sequência por servidor
  **antes**, para o cliente perceber o buraco.
- A chave das células, se um dia vierem, é o servidor (guild). As conversas privadas não pertencem a um:
  precisam de casa própria. Guarde isso ao criar tabelas novas.

## Redis agora?

Não. Ele serviria para avisar entre instâncias (só há uma), dividir o limite de pedidos (idem) e guardar cache
(nenhuma consulta lenta foi medida). **E só instalá-lo não habilita duas instâncias:** a tabela acima inteira
continua em memória. Reabre se o degrau 6 vier; aí compare `LISTEN/NOTIFY`, NATS e Redis pelo
[cap. 7](07-tempo-real.md).

## O que não fazer

- **Kubernetes para três contêineres.** O Compose com volta automática faz o que se usa.
- **Kafka para avisar chat.** O histórico já está no Postgres.
- **Trocar o Postgres por outro banco** por medo de volume: com prazo de 30 dias, a tabela para de crescer.
- **Dividir o `server` em microsserviços.** Uma pessoa mantém tudo; módulos com fronteira bastam.
- **Chamada direta entre duas pessoas (P2P)** para poupar banda: já foi estudada e descartada pelo dono do
  projeto em 23/12/2026. Só reabra se ele pedir.

## O que medir antes

| Pergunta | Como |
|---|---|
| Quanto da subida o Nexus usa no pico? | `nexus_udp_bytes_enviados_total` no `/metrics` do Nexus, contra um teste de subida real |
| Quantos pacotes/s o Nexus aguenta? | Bots em máquina de teste, subindo até perder; olhe a CPU por thread |
| Quantos clientes o `server` recupera de uma vez? | Gerador com N WebSockets; reinicie e cronometre até todos `SUBSCRIBED` |
| Onde a API satura? | `oha` ou `k6` em carga aberta, em cópia de teste, com a mesma quantidade de dados |
| O pool é gargalo? | Tempo de espera por conexão no `sqlx`, não só o uso |
| Qual o RTO de verdade? | Máquina vazia, backup e segredos: cronometre até o primeiro login |
