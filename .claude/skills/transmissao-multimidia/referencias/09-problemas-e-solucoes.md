# 09. Problemas conhecidos e as melhores soluções

Conteúdo: como usar · voz · vídeo e tela · atraso · conexão · controle remoto · arquivos · as armadilhas de projeto.

## Como usar

1. Ache o sintoma. 2. **Colha a prova** antes de mudar código. 3. Aplique as soluções **em ordem**: a primeira é a
   mais barata que costuma resolver. 4. Meça de novo com o mesmo teste.

Pergunta que corta metade das hipóteses: **é um só ou são todos?** Um recebendo mal: a rede ou máquina dele. Todos mal
de uma pessoa: o envio dela. Todos com todos: o servidor.

## Voz

| Problema | Prova | Soluções, em ordem | Quem faz |
|---|---|---|---|
| **Voz picotada** | som inventado por minuto; perda; fila seca | 1. voz na frente do vídeo; 2. limitar envio de vídeo e arquivo; 3. cópia do quadro anterior; 4. fila adaptativa; 5. DRED | Teams, Meta, NetEq |
| **Robótica** | rajadas de perda de 60 ms ou mais | redundância que cubra a rajada; silêncio em vez de disfarce longo | Opus, NetEq |
| **Eco** | silenciar um por vez: quem, mudo, acaba com o eco é o causador | 1. fone; 2. referência é a mistura final; 3. tirar o próprio app do som capturado; 4. reiniciar o cancelador ao trocar de dispositivo | WebRTC, Discord |
| **Corta o começo da fala** | gravar antes e depois do limiar | pré-rolagem e fechamento lento; detector de voz | |
| **Ruído de teclado** | | rede neural; apertar para falar | Discord com Krisp |
| **Uns altos, outros baixos** | nível de cada um em dBFS | volume automático na origem; volume por pessoa | Discord |
| **Distorce com dois falando** | pico acima de 0 dBFS na mistura | limitador no lugar do corte seco | |
| **Atraso da voz só cresce** | fila de chegada ao longo da chamada | acelerar o som ou encurtar no silêncio; corrigir a diferença de relógio | NetEq |
| **Estalos** | falta de dados na placa de som | buffer maior; nada de trava ou alocação na thread de som | |
| **O jogo fica baixinho na chamada** | redução automática do Windows | não abrir a saída como "comunicação" | Discord |
| **Som ruim ao ligar o fone Bluetooth** | perfil de chamada ativo | usar outro microfone | |

## Vídeo e tela

| Problema | Prova | Soluções, em ordem | Quem faz |
|---|---|---|---|
| **Congela a cada poucos segundos** | chaves por minuto; tamanho delas | 1. acabar com a chave periódica; 2. juntar pedidos; 3. limitar o tamanho; 4. referência longa ou renovação aos poucos | Discord, Meta, Sunshine |
| **Congela e não volta** | pedido de chave sem resposta | repetir o pedido com intervalo até chegar imagem | |
| **Borrado em movimento** | bits por pixel; QP | 1. mais taxa se couber; 2. menos resolução; 3. codec melhor; 4. preset melhor | GeForce NOW, Discord |
| **Letra ilegível** | captura contra recebido, em 100% de zoom | 1. não reduzir a tela; 2. trocar quadros por nitidez; 3. refinar tela parada; 4. AV1 com ferramentas de tela; 5. 4:4:4 | Teams, RDP, Parsec |
| **Franja em texto colorido** | some em cinza? é 4:2:0 | 4:4:4 | Parsec, RDP |
| **Cores lavadas** | faixa e matriz nos dois lados | sinalizar e converter igual; tratar HDR | |
| **Menos quadros que o pedido** | contar em cada etapa: captura, codificador, envio, tela | a primeira que cai é a culpada; codificador obedecendo ao fps real | Discord |
| **Soluço com média boa** | p95 e maior intervalo entre quadros | ritmo de envio; captura por evento; menos cópias | |
| **Um lento piora todos** | taxa por pessoa | camadas de tempo; simulcast; SVC | Jitsi, Signal |
| **Imagem quebrada em blocos** | quadro decodificado sem a referência | não decodificar quadro incompleto; pedir recuperação | |
| **Tela preta** | janela protegida, tela cheia exclusiva, placa híbrida | outro método de captura, automático; avisar no caso de DRM | Discord |
| **CPU alta** | codificador em uso; cópias por quadro | codificador da placa; quadro na GPU do começo ao fim | Parsec |

## Atraso

| Problema | Prova | Soluções, em ordem |
|---|---|---|
| **Passa de 1 s e fica** | ida e volta sob carga contra parada | 1. taxa segue a banda; 2. fila com limite que joga fora o velho; 3. fila inteligente no roteador (fq_codel, CAKE) |
| **Constante, uns 100 ms** | orçamento por etapa ([01](01-cadeia-e-prazos.md)) | tirar B e análise adiante; decodificador sem reordenar; sem fila de suavização; sincronia vertical |
| **Cresce devagar** | fila por minuto | relógios diferentes: corrigir a base ou esticar o som |
| **Som e imagem separados** | palma na câmera, ou padrão com bipe | hora comum às duas faixas; atrasar a que chega antes; som manda |
| **Só em Wi-Fi** | mesmo teste no cabo | 5 ou 6 GHz; prioridade de voz; FEC curto |

## Conexão

| Problema | Prova | Soluções, em ordem | Quem faz |
|---|---|---|---|
| **Não conecta em rede de empresa** | funciona no 4G? | escada até TURN sobre TLS na 443 | TeamViewer, RDP |
| **Demora a aparecer a imagem** | tempo de cada passo | abrir já por um caminho certo e melhorar depois; chave imediata para quem entra | RDP |
| **Cai ao trocar de rede** | | reiniciar o ICE; sessão com identidade própria, e não por IP | |
| **Queda curta encerra tudo** | | pausar, avisar, tentar por um bom tempo | Parsec |
| **Todos caem no deploy** | | escoar salas antes de trocar; retomar sem nova entrada | |
| **Uma rota ruim no pico** | ping por hora e por operadora | outra região; medir antes de mudar | Discord em Roterdã |

## Controle remoto

| Problema | Soluções, em ordem | Quem faz |
|---|---|---|
| **Mouse pesado** | cursor desenhado em quem controla; posição sem reenvio, só a mais nova; depois, o vídeo | VNC, Parsec |
| **Tecla presa** | sinal periódico com o que está apertado; soltar tudo na queda | |
| **Clique no lugar errado** | todo clique leva a posição; coordenada em fração da tela | |
| **Símbolos trocados** | código físico da tecla para atalho e jogo; caractere para texto | |
| **Não mexe em janela de administrador** | elevar com a confirmação do Windows, só naquela sessão | |
| **Golpe do falso suporte** | texto claro, faixa visível, corte a um toque, prazo | Chrome Remote Desktop |

## Arquivos

| Problema | Soluções, em ordem | Quem faz |
|---|---|---|
| **Falha aos 95% e recomeça** | envio retomável | tus, S3 |
| **Erro 413** | limite do proxy: dividir em pedaços, ou ir direto ao armazenamento | |
| **Lento em caminho longo** | mais bytes no ar: partes paralelas, BBR | S3, Aspera |
| **Envio derruba a chamada** | limitar a taxa durante a chamada; protocolo que cede a vez | BitTorrent com LEDBAT |
| **Arquivo corrompido** | hash durante a gravação; temporário e renomear | |
| **Disco cheio** | prazo, cota, limpeza de pendentes, deduplicar por hash | Discord |
| **Vídeo do chat não abre antes de baixar tudo** | `Range` e índice no começo | |
| **Virou hospedagem de malware** | link que vence; download forçado; outro domínio | Discord |

## Armadilhas de projeto

1. **Proteger contra perda sem saber a causa.** Se é congestionamento, mais bytes pioram.
2. **Otimizar o que é fácil de medir.** Codificar em 3 ms em vez de 6 não aparece se a fila tem 200.
3. **Usar a média.** 60 fps de média com uma parada de meio segundo é ruim.
4. **Testar só em casa, no cabo.** Todo protocolo é bom em rede boa.
5. **Copiar configuração de streaming.** Chave a cada 2 s e B-frames são certos no OBS e errados na chamada.
6. **Deixar o ajuste para a pessoa.** O padrão precisa servir; o botão é a exceção.
7. **Fazer um codec ou protocolo por esporte.** Quem fez tinha milhões de usuários em rede ruim ou uma medição que mandava.
8. **Aumentar buffer para esconder um defeito.** Resolve o sintoma e vira atraso permanente.

Fontes: as do capítulo de cada assunto; soluções sem produto ao lado são [prática].
