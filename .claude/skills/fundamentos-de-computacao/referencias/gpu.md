# GPU: execução, memória e conversa com a CPU

Sumário: 1. CPU e GPU resolvem problemas diferentes · 2. Como ela executa · 3. Memória da placa · 4. O modelo de
comandos · 5. Enviar e ler de volta · 6. Filas, cercas e atraso · 7. Codificador e decodificador ·
8. Quando vale a pena · 9. Diagnóstico · 10. Regras práticas

## 1. CPU e GPU resolvem problemas diferentes

| | CPU | GPU |
|---|---|---|
| Meta | Terminar **uma** tarefa logo | Terminar **muitas** iguais por segundo |
| Gasta o silício em | Previsão, fora de ordem, cache grande | Unidades de conta e registradores |
| Espera memória | Escondendo com cache e especulação | Trocando para outro grupo de threads |
| Threads | Dezenas, troca cara | Milhares, troca de graça |
| Ida à memória | 63 ns num Haswell | 226 ns numa RX 6900 XT [gpu-lat] |

A memória da placa tem **mais vazão e mais latência**. Uma RTX 4070 SUPER tem 504 GB/s [4070s], contra 76,8
de um desktop DDR5-4800 [12900k].

## 2. Como ela executa

- As threads andam em grupos que executam **a mesma instrução**: 32 por *warp* na NVIDIA [cuda], de 32 ou 64
  por *wave* na AMD [occupancy].
- Quando um grupo espera memória, a unidade passa para outro já carregado. Precisa haver **trabalho paralelo de
  sobra** para esconder a espera: na casa de milhares de threads. [occupancy]
- **Divergência:** num `if` em que parte do grupo vai para cada lado, a GPU faz os dois lados e desliga quem não
  participa [cuda]. Um `if` igual para o grupo todo é barato.
- **Registradores limitam** quantos grupos cabem. Shader com muitas variáveis vivas reduz os grupos residentes.
  Mais ocupação ajuda quem espera memória, não ajuda quem está preso em conta e pode piorar quem já disputa o
  cache. [occupancy]
- **Precisão menor** (16 bits) dobra a conta em muito hardware e economiza registrador. Confira a qualidade.

Trabalho pequeno demais não enche a placa. Processar 500 itens na GPU quase sempre perde para a CPU.

## 3. Memória da placa

| Tipo no Direct3D 12 | Onde fica (placa dedicada) | CPU escreve | CPU lê | Uso |
|---|---|---|---|---|
| Default | Memória da placa | Não | Não | Quase tudo |
| Upload | RAM, combinação de escrita | Rápido, em sequência | **Muito lento** | Enviar |
| Readback | RAM, com cache | Sim | Rápido | Trazer de volta |
| GPU Upload | Memória da placa, visível à CPU | Rápido, em sequência | **Muito lento** | Enviar sem cópia extra, exige Resizable BAR |

Fontes: [d3d12-heap] [mem-pools] [gpu-upload]. No Vulkan e no Direct3D 11 os nomes mudam, a física é a mesma.

**Combinação de escrita:** a CPU junta escritas num buffer pequeno e despacha linhas inteiras, sem passar pelo
cache. Regras [wc]:

- Escreva em sequência, sem buracos.
- **Nunca leia.** Num teste com 16 MB, a CPU levou 26,7 ms lendo da memória da placa (0,6 GB/s [conta]) e uns 4 ms lendo de RAM sem
  cache [mem-pools]. `*p += x` lê. Comparar também lê.
- Monte numa variável local e copie pronto.

**Alinhamento:** no Direct3D 12, cada linha de textura em buffer ocupa múltiplo de 256 bytes, e cada
sub-recurso começa em múltiplo de 512, salvo quando a placa declara suporte sem restrição [d3d12-tex]. Copiar
`largura × 4` por linha supondo que são contíguas gera imagem inclinada. **Use sempre o passo de linha que a API
informa**, na ida e na volta.

**Estourar a memória da placa** muitas vezes não dá erro: o sistema move recursos para a RAM e tudo fica lento [gpu-upload]. A
criação também pode falhar (`E_OUTOFMEMORY`, `VK_ERROR_OUT_OF_DEVICE_MEMORY`). Trate os dois casos e acompanhe o orçamento
(`QueryVideoMemoryInfo`).

## 4. O modelo de comandos

A CPU não "chama" a GPU. Ela **grava comandos**, entrega numa fila e segue. A GPU executa depois, talvez um ou
dois quadros depois. Daí:

- O tempo da chamada na CPU **não** é o tempo do trabalho. Medir a GPU exige marcação de tempo nela.
- Um recurso usado por um comando entregue **ainda está em uso** depois que a função volta. Só reescreva ou solte
  após a cerca.
- Erros aparecem tarde. Ligue a camada de validação em desenvolvimento.
- Muitas entregas pequenas custam CPU e driver. Junte.

Há motores separados: **3D**, **computação** e **cópia** trabalham em paralelo, sem ordem garantida entre filas a
não ser por cerca [d3d12-filas]. Os blocos de vídeo também são separados.

Compilar shader leva de milissegundos a segundos. Se acontece no primeiro uso, trava a tela: compile na abertura e
guarde o resultado em disco.

## 5. Enviar e ler de volta

**Enviar (CPU para GPU), barato se bem feito:**

1. Um anel de buffers de envio, criado uma vez e mantido mapeado.
2. A CPU escreve na vaga livre.
3. A GPU copia para uma textura **fixa**, criada uma vez.
4. A cerca libera a vaga.

Recriar a textura a cada quadro paga alocação, mapeamento e limpeza, e cria risco de acumular.

**[caso]** O Call convertia cada quadro na CPU e criava uma textura por quadro. Passou a enviar os planos Y, U e V
para três texturas fixas e converter no shader, que faz isso de graça no caminho de desenhar. (Call PR 118)

**Ler de volta (GPU para CPU), caro:** o problema não é a banda, é a **espera**. Ao mapear um recurso que a GPU
ainda não terminou, a CPU para até ela esvaziar os comandos na frente. Duas formas de lidar:

- **Sem saber se terminou:** esperar pelo menos **dois quadros** antes de mapear, como sugere a Microsoft [d3d-map]. Protege a vazão
  e custa 33 ms a 60 fps. [conta]
- **Com cerca e aviso:** o atraso é só o trabalho que falta na GPU mais a cópia, perto de 0,4 ms para 4K em NV12 no PCIe 4.0 x16.
  [conta] Serve para tempo real.

O melhor continua sendo **não ler**: a GPU converte, reduz e codifica, e só o resultado volta.

Quando ler é o certo: o codificador é em software, ou o dado será analisado na CPU. Então **reduza e converta para NV12 na GPU
antes**, copie cedo no quadro, use um anel de 2 ou 3 buffers de leitura e espere pela cerca. Em placa integrada a memória é a mesma e
a viagem some, mas a espera continua. Com duas placas, confira em qual o quadro nasceu e em qual será usado.

## 6. Filas, cercas e atraso

- **Cerca:** um número que só cresce. A GPU marca "cheguei no 42", e a CPU espera ou consulta. Um valor por
  entrega, uma linha do tempo por cerca. [d3d12-filas]
- **Quadros em voo:** 2 ou 3 adiantam trabalho e aumentam a fluidez. Cada um soma até um quadro de atraso.
- **Apresentação:** com sincronia vertical, o quadro espera a próxima atualização da tela. Num monitor de 60 Hz,
  0 a 16,7 ms, 8 em média. Num de 240 Hz, até 4,2 ms.
- **Atraso total é a soma das etapas mais as filas entre elas.** Capturar, converter, codificar, rede, reordenar,
  decodificar, desenhar, apresentar. Meça cada etapa com a hora de entrada e de saída. Quase sempre as filas
  somam mais que o trabalho.

Para **tempo real**: vaga única com o quadro mais novo, um quadro em voo, sem esperar lote. Para **vídeo gravado**:
filas maiores, sem pressa.

## 7. Codificador e decodificador

São **blocos dedicados**, fora dos núcleos de conta. Codificar no NVENC quase não tira desempenho do jogo; o que
tira é a cópia, a conversão de cor e a memória usadas em volta.

- **O preset decide se cabe.** Uma RTX 4090 (Ada), em H.264 1080p de baixa latência [nvenc]; 4K é [conta], dividindo por 4:

  | Preset | 1080p por segundo | 4K por segundo | Tempo por quadro 4K |
  |---|---|---|---|
  | P1 | 910 | 227 | 4,4 ms |
  | P3 | 652 | 163 | 6,1 ms |
  | P5 | 291 | 73 | 13,7 ms |
  | P7 | 247 | 62 | 16,2 ms |

  Em P5 ou P7, uma única tela 4K a 60 quase enche o codificador. A vazão acompanha a frequência da placa.
- Placas GeForce aceitam até **12 sessões** por sistema, somando todas as placas. [nvenc]
- Mais de um codificador só ajuda com várias sessões, ou com divisão de quadro em HEVC e AV1. [nvenc]
- O quadro deve **já estar na memória da placa**, em NV12. O caminho com RGBA obriga uma conversão a mais.
- **Quadro B** e análise futura melhoram a imagem e seguram quadros: desligue em tempo real.
- O decodificador precisa de quadros de referência e pode segurar saída para reordenar. Em transmissão sem quadro
  B, peça baixa latência.
- Codificador de hardware varia por marca, geração e driver. Tenha caminho alternativo em software, e registre no
  log qual foi escolhido.
- Todo evento de um codificador assíncrono precisa ser consumido. Ignorar um aviso de "saída pronta" pode parar a
  entrada sem erro nenhum.

## 8. Quando vale a pena

Faça a conta com o caminho inteiro:

```
tempo na GPU = enviar + esperar vaga na fila + calcular + trazer de volta
```

Vale quando: os dados já estão lá, ou são muitos (na casa do milhão de itens), o cálculo é igual para todos e
independente, há bastante conta por byte movido e o resultado é pequeno ou fica na tela.

Não vale quando: há decisão item a item, dependência em cadeia, poucos dados, ou a resposta volta para a CPU a
cada passo.

## 9. Diagnóstico

| O que se vê | Leitura |
|---|---|
| GPU perto de 100%, CPU folgada | Preso na GPU: resolução, shader, quantidade desenhada |
| GPU baixa, uma thread da CPU em 100% | Preso na CPU: muitas chamadas, muita lógica por quadro |
| As duas baixas, quadros lentos | Espera entre elas: leitura de volta, cerca, sincronia vertical, limitador |
| Memória dedicada no teto e a compartilhada subindo | Estourou a memória da placa |
| Trava só na primeira vez de cada efeito | Compilação de shader |

Teste rápido: reduza a resolução pela metade. Se o tempo cai, o gargalo é a GPU. Ferramentas em medicao.md.

O "uso de GPU" do Gerenciador de Tarefas mostra um motor por vez, e a frequência da placa cai quando sobra tempo:
50% de uso em frequência baixa é bem menos trabalho do que parece.

## 10. Regras práticas

- O dado que nasce na GPU e termina na tela ou no codificador não deve passar pela CPU.
- Crie recursos uma vez, reaproveite sempre, solte depois da cerca.
- A CPU só escreve, e em sequência, na memória de envio.
- Menos quadros em voo, menos atraso; mais, mais fluidez. Escolha de propósito.
- Trate **perda do dispositivo**: atualização de driver, suspensão e travamento da placa apagam tudo o que estava
  nela. Recriar precisa estar no código.
- Teste em placa integrada, em NVIDIA e em AMD. Um PC pode ter duas, e o quadro capturado numa não serve na outra
  sem cópia.
