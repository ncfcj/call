# 05. Grupo e adaptação

Conteúdo: o problema · três formas de servir redes diferentes · camadas · o que o SFU decide · escada de adaptação ·
só o que está na tela · várias regiões.

Mesh, SFU e MCU, com as contas de banda, estão no capítulo 09 da `fundamentos-de-rede` e no 07 da
`arquitetura-de-software`. Aqui fica a mídia.

## O problema

Uma pessoa envia; dez recebem, cada uma com a sua rede, tela e máquina. O Discord documentou a saída mais simples: o
emissor **não manda mais que o espectador mais lento aguenta**. [produto] Um celular no 4G ruim piora a imagem de
todos. As outras saídas existem para evitar isso.

## Três formas

| | **Simulcast** | **Camadas (SVC)** | **Recodificar no servidor** |
|---|---|---|---|
| Como | o emissor manda 2 ou 3 tamanhos | um fluxo em camadas; o servidor corta as de cima | o servidor decodifica e refaz |
| Custo no emissor | codifica 2 ou 3 vezes; sobe ~1,3 vez a taxa | um pouco mais de bits | nenhum |
| Custo no servidor | baixo | mínimo | alto, com GPU |
| Codecs | todos | espacial só em VP9 e AV1; temporal também em H.264, HEVC e VP8 [norma: W3C] | todos |
| Atraso | troca de tamanho espera uma chave | troca imediata para baixo | + um codificador |
| Usam | Signal; Jitsi com VP8 | Jitsi com VP9 e AV1 | Twitch, YouTube |

[prática nos custos]

- **Taxa por pessoa sem camadas** é a quarta saída: o servidor pula quadros descartáveis de quem não aguenta. Barata,
  e limitada: não reduz a resolução.
- **Emissor no centro do custo:** Twitch com várias faixas empurra o trabalho ao PC de quem transmite, que já tem a placa.

## Camadas

Nomes do W3C: `L` = camadas espaciais, `T` = temporais, `S` = fluxos separados.

| Modo | O que é | Bom para |
|---|---|---|
| **L1T2, L1T3** | um tamanho, 2 ou 3 ritmos | tela e H.264; cortar quadros sem quebrar a sequência |
| **L3T3** | três tamanhos que dependem uns dos outros | melhor compressão |
| **L3T3_KEY** | dependem só na chave | troca limpa no SFU; o meio-termo usual |
| **S3T3** | três tamanhos independentes | simulcast num fluxo só |

- Em T2, metade dos quadros é descartável: 60 vira 30 sem pedir nada ao emissor.
- O SFU precisa saber a camada de cada pacote. Com cifra de ponta a ponta ele não lê o vídeo, então a informação vai
  numa extensão do cabeçalho, como o *Dependency Descriptor* do AV1.
- Codificador de placa costuma ter camada temporal e quase nunca a espacial. Confira antes de desenhar.

## O que o SFU decide, por pessoa

1. **Quanto cabe?** Estimativa de banda daquela conexão, com atraso e perda (skill `udp-tela-em-tempo-real`).
2. **O que vai?** Áudio primeiro. Depois os vídeos pequenos; por fim, sobe o que está grande na tela. O Signal faz
   assim: exclui o que passa do tamanho pedido, dá prioridade às camadas menores e completa os destaques. [produto]
3. **Troca limpa:** reescrever sequência, hora e identificação do quadro, para o decodificador ver um fluxo contínuo.
   O Signal chama isso de **a parte mais difícil de um SFU**. [produto]
4. **Pedidos juntos:** dez pessoas pedindo chave viram um pedido.
5. **Subir devagar, descer na hora.** Sem essa diferença, a qualidade fica em sanfona.

Dos SFUs abertos que o Signal avaliou, só dois tinham controle de congestionamento adequado. [produto] É a primeira
coisa a olhar ao comparar um.

## Escada de adaptação

Quando não cabe, em que ordem ceder:

| Conteúdo | 1º | 2º | 3º | Por último |
|---|---|---|---|---|
| Conversa com câmera | qualidade | resolução | quadros | pausar o vídeo, manter a voz |
| Jogo e controle | qualidade | resolução | quadros até 30 | avisar e pausar |
| Texto | quadros até 5 | qualidade | resolução | |

- **Falta de CPU também é motivo.** O Jitsi observa se o limite é a CPU, troca para um codec mais leve e depois pede
  menos vídeos. Volta aos poucos. [produto] A Meta troca AV1 por H.264 quando codificar demora ou a bateria acaba.
  [produto]
- **Avise a pessoa.** "A sua internet está lenta" evita que ela culpe o outro.
- **Voltar também é projeto.** Num estudo, algumas ferramentas levaram até ~50 s para recuperar a qualidade depois de
  uma queda curta. [estudo: arXiv 2105.13478]
- **O codificador é parte do controle de rede.** No Salsify, o codificador entrega cada quadro no tamanho que a rede
  aceita naquele instante, em vez de perseguir uma média. Teve menos atraso que FaceTime, Skype e WebRTC, e imagem
  melhor em rede variável. [estudo: NSDI 2018]

## Só o que está na tela

- Só quem assiste recebe, e **ninguém transmite se ninguém assiste**. O Discord faz os dois. [produto]
- Peça o tamanho em que o vídeo será mostrado. Miniatura não precisa de 1080p.
- Em sala grande, só os últimos que falaram (*last-N*, no Jitsi).
- Janela minimizada: pare de pedir vídeo, mantenha a voz.

## Várias regiões

| Desenho | Quem | Efeito medido |
|---|---|---|
| Um servidor por sala | Zoom, Webex, Discord | bom se todos estão perto; na Europa, Zoom teve 90 a 150 ms, por usar servidores nos EUA |
| Cada um no mais próximo, servidores ligados entre si | Meet | 30 a 40 ms na Europa, e um pouco pior dentro dos EUA |

[estudo: arXiv 2109.13113, dados de 2021]

O Discord levou a voz para a borda da Cloudflare em 2025 e 2026. Em Frankfurt, ping 34% menor e perda 42% menor. Em
outros lugares **piorou**: em Roterdã, um enlace saturado entre operadoras passou de 1 s no pico, e a mudança foi
desfeita. [produto] **Mais perto no mapa não é mais perto na rede.**

Fontes: [bibliografia.md](bibliografia.md), N18, A6 a A8, P2, P5, P7, P11, P12.
