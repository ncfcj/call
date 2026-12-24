# 12. Decisões

Conteúdo: sete perguntas · protocolo · codec de vídeo · áudio · servidor ou direto · fazer ou usar pronto · arquivo ·
listas de conferência.

## Sete perguntas

1. **Prazo:** quanto atraso o uso aceita, contando a volta?
2. **Quantos** enviam e quantos recebem, no pico?
3. **Conteúdo:** voz, câmera, jogo, texto, arquivo?
4. **Quem** são os dois lados: app próprio, navegador, aparelho de terceiros?
5. **Pior rede e pior máquina** que precisa funcionar?
6. **Quem paga** a banda, a CPU e a licença?
7. **O que acontece quando falha:** piora, pausa, avisa ou cai?

Escolha o mais simples que atende e anote o que faria mudar.

## Protocolo

```
É arquivo?
├─ Sim → HTTP. Acima de ~10 MB, envio retomável. Os dois online e nada de servidor? iroh, WebRTC ou wormhole
└─ Não → alguém responde ou controla?
   ├─ Sim → os dois lados são seus?
   │        ├─ Sim → UDP: WebRTC enxuto (str0m, libwebrtc), ou QUIC com datagramas
   │        └─ Há navegador → WebRTC padrão
   └─ Não, só assiste → quantos?
            ├─ até centenas, < 1 s → WebRTC por SFU (WHIP e WHEP para ligar ferramentas)
            ├─ milhares, 2 a 5 s → LL-HLS
            ├─ milhares, 10 s ou mais → HLS ou DASH
            └─ um ponto a outro, com qualidade → SRT
```

MoQ entra quando virar RFC e houver duas implementações que conversem entre si.

## Codec de vídeo

| Situação | Primeira escolha | Volta |
|---|---|---|
| App próprio, placas variadas | H.264 em hardware | OpenH264 |
| Todos com RTX 40, RX 7000, Arc ou mais novas | AV1 em hardware | H.264 |
| Texto e apresentação, poucos quadros | AV1 em software, com ferramentas de tela | H.264 em resolução nativa |
| Texto colorido em que a cor importa | HEVC ou H.264 em 4:4:4 | 4:2:0 em resolução maior |
| Rede local, atraso mínimo | HEVC ou H.264 com taxa alta; codec só de quadros independentes | |
| Navegador desconhecido | VP8 ou H.264 | |
| Ao vivo por CDN | H.264, mais AV1 ou HEVC | |

**Trocar de codec só compensa** se: a banda é o gargalo medido; os dois lados têm hardware; e o ganho aparece no
**seu** conteúdo com o **seu** codificador. Os 30% das manchetes vêm de codificador lento.

## Áudio

Opus, 48 kHz, 20 ms. Voz 32 a 64 kbps; música 96 a 128 em estéreo. Perda abaixo de 1%: disfarce. De 1% a 10%: cópia do
quadro anterior. Rajadas longas: DRED. Só pense em outro codec se precisa funcionar abaixo de ~12 kbps.

## Servidor ou direto

| | Servidor no meio | Direto |
|---|---|---|
| A favor | esconde o IP, resolve NAT, uma subida só, retomada simples | sem custo de banda, um salto a menos |
| Contra | banda, um ponto a manter | IP à mostra, 5% a 30% não conectam, não cresce |
| Escolha | grupo, estranhos, chat | dois aparelhos do mesmo dono, jogo na mesma cidade |

Com servidor perto e boa rede, o salto custa poucos ms. No Call, a conexão direta foi **descartada** em 23/12/2026.

## Fazer ou usar pronto

| Peça | Recomendação |
|---|---|
| Codec, cifra, cancelamento de eco | **sempre pronto** |
| ICE, DTLS, SRTP | pronto |
| Controle de taxa | pronto para começar; próprio só com bancada que prove o ganho |
| SFU | pronto, salvo limite medido (Signal) ou controle total desejado (Discord, Nexus) |
| Captura | direto na API do sistema |
| Regras de qual qualidade para quem | próprio: é o produto |
| Envio de arquivo | tus ou S3 |

## Listas de conferência

**Antes de mexer na mídia**
- [ ] Qual o sintoma, com número, em qual versão e em quais máquinas?
- [ ] Um só ou todos? Cabo e Wi-Fi?
- [ ] Em qual etapa da cadeia? Que medição mostra?
- [ ] Como Discord, Parsec, WebRTC ou outro resolve isto ([09](09-problemas-e-solucoes.md))?
- [ ] Qual teste falha hoje e deve passar depois?

**Antes de trocar codec ou ajuste do codificador**
- [ ] Os dois lados têm em hardware? Qual o plano B?
- [ ] O app antigo entende, ou a sala negocia?
- [ ] Medidos: qualidade na mesma taxa **real**, atraso, tamanho da chave, obediência à taxa?
- [ ] Testado com jogo, texto e tela parada?
- [ ] Licença conferida?

**Antes de lançar tela ou câmera**
- [ ] Entra no meio e vê imagem em menos de 1 s?
- [ ] Banda cai pela metade: piora sem congelar? Volta em quanto tempo?
- [ ] 5% de perda: a voz segue limpa?
- [ ] Um espectador lento: os outros não mudam?
- [ ] Uma hora no ar: memória, fila e sincronia estáveis?
- [ ] Troca de monitor, de fone, de rede e suspensão do PC?
- [ ] O log diz codificador, taxa, perdas, congelamentos e motivo?

**Antes de lançar envio de arquivo**
- [ ] Limite de tamanho, cota, prazo e limpeza de pendentes?
- [ ] Queda no meio: continua?
- [ ] Nome, tipo e download forçado conferidos?
- [ ] Envio durante a chamada não estraga a voz?
- [ ] Disco cheio: erro claro, sem derrubar o banco?
