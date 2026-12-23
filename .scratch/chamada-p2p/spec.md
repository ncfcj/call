# Conexão direta entre duas pessoas (P2P)

Status: needs-info
Prioridade: média (35; o Nilton pediu a spec em 23/12/2026)
Depende de: o teste real da v0.28.1 entre dois PCs (`atraso-da-tela`), para comparar com um caminho que já funciona bem
Bloqueia: nada; ajuda a `atraso-da-tela`, a `acesso-a-tela-compartilhada` e o `jogo-remoto`

Reescrita em 23/12/2026. O rascunho anterior era para o LiveKit e só tratava da voz na chamada privada.
O que está como **[palpite]** ainda não foi medido.

## Resumo

- **É viável, com o que já temos.** O `str0m`, sem nenhuma mudança, conectou dois apps através de
  dois roteadores comuns no laboratório.
- **O ganho depende de onde cada um está.** Entre dois amigos longe do servidor, o atraso da rede cai
  mais ou menos pela metade. Quando o Nilton transmite de casa, **não muda quase nada**: o servidor
  está na mesma rede que ele.
- **O servidor continua sendo a base.** Toda chamada começa por ele, e o caminho direto entra depois,
  sozinho, quando funciona. Se falhar, a imagem volta para o servidor e a chamada não cai.
- **O custo é a privacidade:** no caminho direto, cada pessoa pode ver o IP da outra.
- **Primeiro passo: uma sonda**, que mede o caminho direto entre os PCs do grupo sem mandar vídeo por
  ele. O resultado decide se o resto vale a pena.

## O que o TailRemote faz

Lido no código, versão `f35f252`:

| O que ele tem | O que isso significa para nós |
| --- | --- |
| A mídia vai de um computador ao outro, sem servidor no meio | É a parte que esta spec traz |
| Ele **não atravessa roteadores sozinho**: não usa STUN nem TURN, só endereços locais | Quem faz isso é o Tailscale, instalado nos dois lados |
| Fora da rede local, os dois precisam da mesma VPN | Não serve para um chat: cada amigo teria de instalar e entrar em outra conta |
| É um para um, sem salas | Não resolve cinco pessoas no canal |

Boa parte do desempenho dele vem da captura, do codificador e do ritmo de envio, não do P2P. Isso é
assunto da `atraso-da-tela`. A licença é AGPL-3.0: dá para aprender com o projeto, mas não copiar
código dele para cá.

## Quanto se ganha

### Por quem está na chamada

| Quem transmite e quem assiste | Hoje | Direto | Ganho |
| --- | --- | --- | --- |
| Dois amigos, cada um na sua casa | internet até a casa do Nilton, e de lá até o outro | internet entre os dois | **grande** |
| Dois amigos na mesma casa, longe do servidor | sai para a internet e volta | rede local | **enorme** |
| O Nilton e um amigo | rede local até o servidor, e internet até o amigo | internet até o amigo | quase nenhum no atraso |
| Dois PCs na casa do Nilton | rede local | rede local | quase nenhum |

Nas duas últimas linhas, o direto ainda pode ajudar de outro jeito: ele não passa pelo WSL2 nem pelo
Docker do servidor, suspeitos da perda de pacotes vista em 22/12. Essa perda **ainda não foi
localizada**, e a sonda ajuda a achar: ela compara os dois caminhos.

### Medido no laboratório

Rede simulada, com o `nexus-transporte` de verdade (Nexus `be47a8a`), quadros sintéticos a 60 fps por
30 s e 12 ms de ida em cada trecho. O tempo vai do envio do quadro até ele chegar inteiro, sem
captura, codificação nem desenho.

| Vídeo | Caminho | Perda por trecho | Mediana | p95 | p99 |
| --- | --- | --- | --- | --- | --- |
| 4K60 (25 Mbps) | servidor, 2 trechos | 0% | 24 ms | 24 ms | 24 ms |
| | **direto** | 0% | **12 ms** | **12 ms** | **12 ms** |
| | servidor, 2 trechos | 0,5% | 52 ms | 91 ms | 110 ms |
| | **direto** | 0,5% | **13 ms** | **61 ms** | **68 ms** |
| | servidor, 2 trechos | 2% | 89 ms | 126 ms | 148 ms |
| | **direto** | 2% | **47 ms** | **74 ms** | **94 ms** |
| 8 Mbps | servidor, 2 trechos | 2% | 61 ms | 109 ms | 133 ms |
| | **direto** | 2% | **23 ms** | **67 ms** | **88 ms** |

Dois casos em que o direto **não** ganha, em 25 Mbps:

| Caso | Pelo servidor | Direto |
| --- | --- | --- |
| Servidor na casa de quem transmite (0,5 ms até ele, 1% de perda até o amigo) | 37 / 67 / 80 ms | 36 / 66 / 75 ms |
| Direto tão longo e com tanta perda quanto os dois trechos somados (24 ms, 4%) | 89 / 126 / 148 ms | 94 / 169 / 215 ms |

Os três números são mediana, p95 e p99. O segundo caso existe porque o servidor reenvia o que se perde
em cada trecho, e por isso recupera mais rápido. Conclusão: **o app compara os dois caminhos e usa o
melhor**; não assume que direto é sempre melhor.

Para repetir: `laboratorio-p2p.rs`, em `conexao-p2p/` nos arquivos do projeto.

### Banda

Cada pessoa que assiste pelo servidor em 4K60 gasta 25 Mbps de subida da casa do Nilton. Se dois
amigos transmitem um para o outro direto, esse gasto some. Em troca, no direto quem transmite sobe uma
cópia por pessoa: com três assistindo em 4K60, são 75 Mbps da internet dele. Por isso o P2P vale para
pares, não para a sala inteira.

## Dá para conectar?

O problema é o roteador de cada casa, que só deixa entrar resposta ao que saiu. A saída conhecida: os
dois descobrem o próprio endereço visto de fora, trocam pelo servidor e mandam pacotes ao mesmo tempo.

Resultado no laboratório, com 15 ms de ida e roteadores que só aceitam resposta do endereço e porta
exatos:

| Rede dos dois lados | Conectou? |
| --- | --- |
| Endereço público ou IPv6 aberto nos dois | sim, em 90 ms |
| Roteador comum nos dois | **sim, em 390 ms** |
| Roteador comum nos dois, sem descobrir o endereço de fora (o TailRemote sem o Tailscale) | não |
| Endereço público de um lado, roteador "simétrico" do outro | sim, em 105 ms |
| Roteador comum de um lado, "simétrico" do outro | não |
| "Simétrico" nos dois (algumas redes de celular e de empresa) | não |

**Quantos pares conectam no mundo real:** um [estudo com 4,4 milhões de
tentativas](https://arxiv.org/abs/2604.12484) mediu 70%, com variação de 7 pontos. O Tailscale, com
muito mais truques, [diz passar de 90%](https://tailscale.com/blog/nat-traversal-improvements-pt-1). Nosso
grupo é pequeno, então a média diz pouco: a sonda responde.

O IPv6 ajuda bastante, porque dispensa a tradução de endereços: [60% dos usuários no
Brasil](https://teletime.com.br/28/10/2026/brasil-ipv6-60/) já têm. Hoje o Nexus só fala IPv4.

**Quem não conecta direto continua pelo servidor**, como hoje. Por isso não precisamos de um servidor
TURN: o nosso já faz esse papel.

## Como a pessoa usa

Nada muda no jeito de chamar, transmitir ou assistir. O que aparece:

- Ao lado do atraso da tela, o caminho: "18 ms, direto" ou "42 ms, pelo servidor".
- Em Configurações > Voz, **Conexão direta**, com uma linha que explica: "Menos atraso. A outra pessoa
  pode ver o seu endereço de IP." As opções dependem da decisão no fim desta spec.
- O log anota cada tentativa: que tipo de caminho achou, em quanto tempo, e por que voltou ao servidor.

## Como funciona

### Começa pelo servidor, melhora sozinho

1. Os dois entram na sala pelo Nexus, como hoje. A imagem aparece no mesmo tempo de hoje.
2. Quando alguém começa a assistir, os dois apps conferem se podem conectar direto. **Nenhum endereço
   é enviado antes de os dois aceitarem.**
3. Eles trocam os endereços pelo servidor e tentam conectar, em segundo plano, por até 10 s.
4. Conectou: o app compara os dois caminhos por 3 s (ida e volta e perda). Só troca se o direto for
   melhor por pelo menos 5 ms, ou se perder menos pacotes **[palpite]**.
5. A troca acontece num quadro-chave, que chega pelo direto enquanto o servidor ainda manda. Só depois
   dele o servidor para de mandar aquela tela para aquela pessoa.
6. Quem recebe vigia o caminho. **500 ms sem nada** (há um sinal de vida a cada 100 ms) e a imagem
   volta ao servidor, com um quadro-chave novo. Meta: até 1 s de imagem parada.
7. Depois de uma queda, tenta de novo em 30 s, depois em 2 min, depois em 10 min.

A conexão direta sobrevive a uma queda da sinalização: se o Nexus reinicia, ela continua, e o app a
associa de novo à mesma pessoa pela identidade do Call, já que o número dela na sala muda.

O passo 6 tem de ser nosso: no laboratório, a biblioteca levou **23 s** para avisar que o caminho direto
tinha caído.

### O que vai por onde

| O quê | Caminho | Por quê |
| --- | --- | --- |
| Tela e o som dela | direto, se for melhor | É o que mais sente o atraso e o que mais gasta banda |
| Movimento do mouse, no controle remoto | direto, se for melhor | Atraso |
| Cliques e teclas | **os dois** ao mesmo tempo | São poucos bytes; vale o que chegar primeiro, e o número da ação descarta a cópia |
| Voz na chamada privada | **os dois** ao mesmo tempo | ~200 kbps a mais; a voz não corta quando um caminho cai |
| Câmera na chamada privada | direto, se for melhor | Igual à tela |
| Voz e câmera nos canais | servidor | Várias pessoas; o direto multiplicaria a subida de cada uma |
| Pedidos, permissão do controle, entrar e sair | servidor | Ele carimba quem é quem |

### Quantos diretos por transmissão

Na primeira versão, **um**: quem controla o computador ou, sem controle, a primeira pessoa que
conseguir. Os outros assistem pelo servidor. Quem transmite sobe no máximo duas cópias.

O vídeo é codificado uma vez só. Cada caminho tem o seu regulador de banda, e vale a regra de 21/12: a
internet lenta de uma pessoa só tira fluidez dela. No direto, quem pula os quadros é o app de quem
transmite, com a mesma lógica que hoje está no servidor.

### Segurança

- A mídia direta vai cifrada (DTLS-SRTP), como hoje. A impressão digital da chave de cada um chega pelo
  servidor, que carimba o remetente. O servidor não vê o que passa pelo direto, mas é nele que se
  confia para dizer quem é quem.
- **Controle remoto:** hoje há duas barreiras, o servidor e o app do host. No direto sobra a do host,
  que é a que decide. A permissão continua passando pelo servidor, e o corte no host fecha os dois
  caminhos.
- Tirar alguém da sala, sair ou perder a permissão fecha o direto na hora, nos dois lados.
- O app só aceita pacotes no direto de quem apresentar a senha daquela tentativa (o ICE já faz isso).

### Onde mexe

| Lugar | Mudança |
| --- | --- |
| `nexus-transporte` | Na `Conexao`: endereço visto de fora, endereços que chegam depois da oferta, e o tempo de ida e volta. O `str0m` já oferece os três. `rede.rs` ganha roteadores simulados |
| `nexus-proto` | Campo `direto` no `Entrar`, como o `controle`; mensagens de convite, aceite, oferta, resposta, endereço e fim, repassadas com o remetente carimbado; "estou recebendo a tela de X pelo direto" |
| `nexus-sfu` | Repassar essas mensagens só dentro da sala, com limite de ritmo. Pausar a tela de quem recebe pelo direto **sem** tratar como "deixou de assistir", o que encerraria o controle remoto. Avisar quem transmite quando ninguém precisa da cópia do servidor |
| `nexus-cliente` | A segunda conexão, a escolha do caminho, a vigia e a junção das cópias. Um socket IPv4 e um IPv6 |
| Lógica de pular quadros (`descarte.rs`) | Sai do `nexus-sfu` para um lugar que o cliente também use |
| `call-desktop` | A configuração, o indicador e o log |

O endereço visto de fora vem de um servidor STUN público, o mesmo tipo que o nosso servidor já usa
(Cloudflare). O Nexus sozinho não basta: quem está na casa do Nilton chega a ele por um endereço
interno. A pergunta tem de sair do **mesmo socket** da conexão direta.

O app oferece também os endereços das outras placas de rede. Assim, a mesma casa conecta pela rede
local, e quem já usa Tailscale ou outra VPN conecta por ela sem configurar nada.

O banco e a API do Call não mudam. Versões antigas do app continuam na mesma sala, pelo servidor. O
deploy do Nexus vem antes da release do app.

## Opções descartadas

| Opção | Por que não |
| --- | --- |
| Exigir o Tailscale, como o TailRemote | Cada amigo teria de instalar e criar conta; quem já tem aproveita mesmo assim |
| Embutir o Tailscale (`tailscale-rs`) | A [prévia de abril de 2026](https://tailscale.com/blog/tailscale-rs-rust-tsnet-library-preview) era experimental e ainda não conectava direto |
| `iroh` (P2P em Rust sobre QUIC) | Conecta bem, mas teríamos de refazer sobre ele o vídeo, o reenvio e a banda que o Nexus já tem |
| Um servidor TURN | O Nexus já é o plano B |
| Todos com todos, sem servidor | A subida de cada um multiplica pelo número de pessoas |

## Ordem do trabalho

Cada item é uma issue e um PR que funciona sozinho.

1. **Sonda.** Os dois apps tentam o caminho direto numa chamada comum e mandam só pacotes de teste. O log
   guarda se conectou, por qual tipo de endereço, em quanto tempo, e a ida e volta e a perda de cada
   caminho. Inclui IPv6, os roteadores simulados nos testes e o consentimento, porque a sonda já mostra
   o IP.
2. **Parar e decidir**, com uma semana de uso do grupo **[palpite]**. Seguir se o direto for melhor em
   pelo menos metade dos pares que usam tela **[palpite]**. Se a sonda mostrar que a perda está no
   servidor, consertar o servidor vem antes: isso ajuda todo mundo.
3. **Tela, som da tela e controle remoto pelo direto**, para uma pessoa, com a volta ao servidor.
4. **Chamada privada:** a voz pelos dois caminhos e a câmera pelo direto.
5. **Só se a sonda pedir:** abrir a porta no roteador (UPnP e PCP), para os pares que não conectam;
   mais de um direto por transmissão.

## Metas

| O quê | Meta |
| --- | --- |
| Tempo até a primeira imagem | igual ao de hoje |
| Conectar direto, quando dá | até 2 s |
| Troca de caminho | sem quadro perdido nem tela preta |
| Queda do direto | imagem de volta em até 1 s; a voz não corta |
| Atraso da rede no direto | metade da ida e volta entre os dois, mais até 5 ms |

## Plano de testes

Automatizados, na rede simulada:

- As seis combinações da tabela de roteadores, com o resultado esperado de cada uma.
- Dois apps atrás do mesmo roteador, que não devolve para dentro (o caso da Vivo).
- Cortar o direto no meio: imagem de volta em até 1 s e nenhum pacote de voz faltando.
- O direto pior que o servidor: o app fica no servidor. Caminhos parecidos: não fica trocando.
- Cliques e teclas pelos dois caminhos: cada um aplicado uma vez, também durante a queda.
- Um dos dois com a conexão direta desligada: nenhum endereço sai de nenhum dos lados.
- Três assistindo, um pelo direto: os outros dois não sentem a troca.
- Tirar da sala e cortar o controle fecham os dois caminhos.
- App antigo e novo na mesma sala.

De verdade, com dois PCs:

- Duas casas; a mesma casa; um dos dois no 4G; um com VPN ligada.
- Tirar o cabo e passar para o Wi-Fi no meio da transmissão.
- Parar o Nexus por 1 min na chamada privada: a voz e a imagem continuam pelo direto.
- O firewall do Windows: conferir se aparece alguma pergunta na primeira conexão.

**Aceite:** uma noite de uso com tela e controle remoto, sem chamada caída, e o atraso no log menor que o
do servidor nos pares em que o app escolheu o direto.

## O que o Nilton decide

**Com quem o app pode conectar direto**, já que isso mostra o IP. O IP revela a cidade aproximada e a
operadora, e permite ataques para derrubar a internet da pessoa.

- **Só com amigos, ligado por padrão (recomendado).** O Signal e o Telegram [fazem parecido com os
  contatos](https://techcrunch.com/2023/11/03/psa-chat-call-apps-reveal-ip-address). Quem não quiser,
  desliga. O app já conhece a lista de amigos, então o servidor não muda.
- **Com qualquer pessoa do canal.** Mais pares ganham, mas um desconhecido no servidor veria o IP.
- **Desligado por padrão.** O mais privado; pouca gente vai ligar.

Em todas, os dois lados precisam permitir.

## Fora desta spec

Android (segue as mesmas mensagens, depois do desktop), navegador, chamada que começa com o servidor do
Call fora do ar, transferência de arquivos direta, e o que o TailRemote faz na captura e no codificador
(`atraso-da-tela`).
