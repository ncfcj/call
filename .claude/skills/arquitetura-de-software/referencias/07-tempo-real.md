# 7. Tempo real: conexões, fan-out e mídia

Sumário: [conexão longa](#a-conexão-longa-muda-tudo) · [fan-out](#fan-out) · [presença](#presença) ·
[vários nós](#mais-de-um-nó-de-websocket) · [barramento](#qual-barramento) · [reconexão](#reconexão-em-massa) ·
[mídia](#mídia-malha-sfu-ou-mcu) · [banda](#a-conta-do-sfu) · [vários SFUs](#mais-de-um-sfu) ·
[regiões](#várias-regiões)

Congestionamento, FEC, quadro-chave e fila de vídeo estão na skill `udp-tela-em-tempo-real`.

## A conexão longa muda tudo

- A carga é o **número de conexões e de envios**, não de pedidos.
- Um nó novo **não** alivia os antigos: as conexões ficam onde estão. É preciso escoar aos poucos.
- Deploy corta conexões. O cliente **vai** reconectar; o desenho começa por aí.
- O balanceador distribui na abertura. "Menos conexões" é melhor que rodízio.
- Proxy e NAT derrubam conexão parada. Mande sinal de vida abaixo do menor prazo do caminho.
- Conexão meio aberta existe: sem sinal nos dois sentidos, o servidor conta fantasmas.

## Fan-out

Trabalho = eventos × quem recebe. Num grupo em que todos falam, cresce com o **quadrado**: mil pessoas com
uma mensagem cada são um milhão de entregas; cem mil, dez bilhões. [relato: Discord, 2023]

O que se faz, do mais barato ao mais caro:

1. **Serializar uma vez** e compartilhar os bytes.
2. **Só mandar a quem olha.** O Discord marcou como passivas as conexões de quem não está com o servidor
   aberto: cerca de 90% das ligações em servidores grandes, e 90% menos trabalho. É o maior ganho.
3. **Juntar eventos** em janelas curtas (50–200 ms) quando não são mensagens.
4. **Descartar o que ficou velho:** só o último "digitando" ou o último estado importa.
5. **Dividir o trabalho** de um grupo grande entre vários repassadores.
6. **Buscar em vez de empurrar** em grupos enormes: aviso "há novidade", e o cliente pede.

**Fila por conexão, com limite e regra.** Uma conexão lenta não pode segurar as outras. Desligar e deixar
recarregar é uma regra boa, se a recarga for barata.

## Presença

Parece simples e costuma ser o que mais gasta: cada entrada avisa todos, cada queda de rede gera dois
eventos, e nada disso precisa durar.

- Estado efêmero com **um dono** (o nó da conexão) e **prazo**: se o dono morre, a presença vence sozinha.
- Atraso proposital para o "saiu" (alguns segundos) engole as piscadas.
- Em grupo grande, mande a presença só de quem está na tela.

## Mais de um nó de WebSocket

O problema: a mensagem entra pelo nó A e metade das pessoas está no nó B. Dois desenhos:

| | **Barramento** | **Dono por chave** |
|---|---|---|
| Como | Todo nó assina no barramento os canais de quem está nele | Cada canal tem um nó dono; os outros repassam a ele |
| A favor | Simples; nós iguais | Ordem por canal; estado em memória com um escritor |
| Contra | O barramento é peça central | Descobrir o dono, mover quando ele cai |
| Quem usa | A maioria até bem longe | Slack (hash consistente do canal), Discord (um processo por servidor) |

**Comece pelo barramento.** O dono por chave se paga quando há estado quente por canal ou grupo gigante.

O Slack separa três papéis: porteiros com as conexões, perto do usuário; servidores de canal, com o estado;
e administradores, sem estado, que acham o canal certo. [relato] É o desenho para imitar **em grande**.

### Checklist da segunda instância

Procure tudo que é `Mutex<HashMap>` global: conexões, presença, bilhetes de entrada, limites de taxa,
chamadas, temporizadores. Para cada um: vai para o banco, vai para o barramento, vira token assinado ou
fica preso à conexão? O [cap. 8](08-escalar-o-call.md) faz isso para o Call.

## Qual barramento

| | `LISTEN/NOTIFY` | NATS básico | Redis pub/sub |
|---|---|---|---|
| Entrega | No máximo uma vez | No máximo uma vez | No máximo uma vez |
| Peça nova | Não | Sim, leve | Sim; serve também de cache e limite |
| Limite | Menos de 8.000 bytes por aviso; exige conexão fixa | Tamanho configurável | Memória do assinante lento |
| Bom para | Um banco, poucos avisos por segundo | Muitos canais que nascem e morrem | Quem já usa Redis |

[norma: documentação de cada um]

- `NOTIFY` vai **dentro da transação**: sai se, e só se, ela terminar. É uma vantagem real.
- O preço: o commit com `NOTIFY` pega uma trava global e põe os commits em fila. Uma medição parou perto de
  **2.900 gravações/s**; juntando avisos em lotes **fora da transação**, chegou a cerca de 60 mil, mas aí se perde
  a garantia do item acima e é preciso reler de tempos em tempos. [relato: DBOS, que vende produto sobre Postgres] A Recall.ai caiu por
  isso. [relato] O Postgres 19 melhorou o **despertar** de quem não ouve aquele canal; as fontes divergem
  sobre a trava ter saído, então meça na sua versão.
- **O aviso pode derrubar a gravação.** A fila tem 8 GB por padrão; um ouvinte parado dentro de uma transação
  impede a limpeza e, cheia, o commit com `NOTIFY` falha. Conexão só para ouvir, sem transação aberta, e olho em
  `pg_notification_queue_usage()`. [norma]
- Mande só o **id** no aviso e busque o dado, ou mande o dado e aceite o limite.
- **O barramento também perde.** Se ele piscar com os WebSockets abertos, o cliente não sabe que faltou
  algo. Remédios: número de sequência por canal, ou, ao religar o barramento, mandar os clientes
  conferirem o histórico.

## Reconexão em massa

Um reinício vira degrau: N clientes, cada um com bilhete, autenticação, inscrições e lista de online.

- Sorteio **largo** desde a primeira tentativa. Se todos esperam entre 1,0 e 1,25 s, N conexões chegam em
  250 ms.
- Entrada barata: menos consultas por conexão, dados prontos, limite de quantas aberturas ao mesmo tempo.
- O servidor pode pedir calma: "volte em X segundos", com X sorteado.
- Ao encerrar, feche em ondas.
- App fechado no celular recebe por outro caminho (FCM no Android): fornecedor externo, com limite de taxa e sem
  garantia de entrega. Trate como mais um fan-out.
- **Teste o reinício com N clientes de verdade.** É o teste de carga que mais importa num chat.

## Mídia: malha, SFU ou MCU

| | Malha (P2P) | **SFU** (repassa) | MCU (mistura) |
|---|---|---|---|
| Subida de cada um | N − 1 fluxos | 1 | 1 |
| CPU do servidor | Zero | Baixa | Alta: decodifica e codifica |
| Banda do servidor | Zero | Alta | Baixa |
| Atraso | O menor | Pequeno | Maior |
| Quando | 2 pessoas | O padrão | Telefonia, gravação, cliente muito fraco |

O Discord não usa malha também porque ela mostra o IP de um ao outro e complica moderação. [relato]

## A conta do SFU

Saída = Σ (cada fluxo × quantos o recebem). Com N pessoas, todas enviando: **N × (N − 1) × taxa**.

- Um pacote de 20 ms a 192 kbps tem 480 bytes, mais ~60 de cabeçalhos: **~216 kbps** no fio. [conta]
- O que limita: primeiro a **banda de saída**, depois **pacotes por segundo**, e só então CPU de cifra.
- Quem reduz a conta: não mandar silêncio, mandar só os que falam, mandar só o vídeo que está na tela,
  camadas de qualidade (simulcast, SVC).
- Quem não consegue UDP precisa de TURN (de preferência em 443 com TLS), e a mídia dele passa por **dois**
  servidores: some a banda. Servidor atrás de CGNAT não recebe mídia de fora.
- Criptografia de ponta a ponta impede o servidor de gravar, misturar ou moderar. É cara de pôr ou tirar
  depois: decida cedo.
- Sem camadas, um receptor fraco obriga a escolher: baixar para todos ou perder para ele.

## Mais de um SFU

Nesta ordem:

1. **Uma sala por SFU, várias salas espalhadas.** A chave é a sala; o plano de controle escolhe o SFU na
   entrada e guarda a escolha. Não há coordenação entre SFUs. **Resolve quase tudo** enquanto a sala
   couber em um nó. É o que o Discord fazia: a cada servidor, o nó menos ocupado da região. [relato, 2018]
2. **Salas em cascata:** SFUs repassam entre si. Só para sala que não cabe em um nó ou gente muito longe
   uma da outra. LiveKit e Jitsi fazem assim, com presença separada da mídia. [relatos]
3. **Qualquer ponto da rede:** cada um entra no mais próximo e as faixas correm por árvores internas
   (Cloudflare). É produto de quem tem rede global; compre, não construa.

**Queda de um SFU:** a sala morre com ele. O plano de controle percebe (prazo do registro), escolhe outro
nó, e o cliente entra de novo. Dimensione para o tempo de detectar **mais** o de reentrar.

**Atualizar um SFU:** marque-o como "não recebe sala nova", espere esvaziar com um teto de tempo e só
então troque. Com um SFU só, todo deploy corta chamadas.

## Várias regiões

- A mídia é o que mais ganha com distância curta; o banco pode ficar num lugar só. Comece espalhando
  **só** a mídia.
- O melhor lugar é o que minimiza o **pior** caminho da sala, não o mais perto do primeiro a entrar.
- Meça a partir do cliente (ida e volta a cada região) e deixe-o escolher entre poucas.
- Mais perto nem sempre é melhor: ao levar a voz para a borda, o Discord melhorou muitas regiões e
  **piorou** algumas, por causa das rotas; na Islândia, chamadas mistas foram a 2,7× o ping no primeiro
  teste. [relato] Mude aos poucos, com volta.
