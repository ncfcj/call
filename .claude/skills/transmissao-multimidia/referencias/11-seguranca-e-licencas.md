# 11. Segurança e licenças

Conteúdo: o que proteger · trecho e ponta a ponta · chaves · mídia maliciosa · captura e controle · patentes · licenças de código.

Isto orienta o projeto; não é parecer de advogado. Antes de cobrar pelo produto ou crescer, confirme patentes com um.

## O que proteger

| Ameaça | Defesa |
|---|---|
| Alguém no caminho ouvir | SRTP, DTLS, QUIC ou TLS, sempre |
| O **servidor** ouvir | cifra de ponta a ponta |
| Entrar na sala sem convite | token curto, por sala, com o que a pessoa pode fazer |
| Descobrir o IP dos outros | servidor no meio; nada de conexão direta entre estranhos |
| Afogar o servidor de mídia | descartar cedo o que não é de sessão conhecida; mudar de endereço |
| Pacote malicioso no decodificador | processo com pouco poder; biblioteca em dia |
| Gravar sem avisar | aviso a todos; nenhuma defesa impede uma câmera apontada |

## Trecho e ponta a ponta

- **Por trecho** (o comum): cada conexão é cifrada, e o SFU vê a mídia aberta.
- **Ponta a ponta:** o quadro é cifrado **depois do codificador e antes dos pacotes**. O SFU repassa sem abrir.
  Mantém-se a cifra por trecho por fora.

| | SFrame (RFC 9605) | DAVE (Discord) |
|---|---|---|
| O quê | formato para cifrar quadro ou pacote | protocolo completo, aberto e auditado |
| Chaves | por sua conta | MLS (RFC 9420) |
| Custo | ~22 bytes por unidade; 1080p60 por quadro, 0,1% da banda; voz, 13% a 18% | parecido |

**O que se perde com ponta a ponta:** gravar, transcrever, moderar e misturar no servidor; recodificar; e o SFU deixa
de ler o vídeo, então a camada e a marca de chave precisam ir no cabeçalho. O Discord deixou de fora os palcos, por
serem públicos. [produto]

**Ainda aparece** para o servidor: quem fala, quando, com quem e quanto.

## Chaves

- Uma chave **por pessoa que envia**. Nunca a mesma chave e contador para dois emissores: com AES-GCM, quebra a cifra.
- Troque quando alguém **entra** (não ouve o passado) e **sai** (não ouve o futuro). O Signal espera 3 s para usar a
  nova, para ela chegar a todos. [produto]
- Grupo pequeno: cada um manda a chave aos outros por canal seguro. Grupo grande: MLS, cujo custo cresce devagar.
- **Conferir:** sem comparar um código por fora, a pessoa confia que o servidor não trocou as chaves. O Discord e o
  Signal mostram o código.

## Mídia maliciosa

- Decodificador é alvo clássico: código antigo, em C, comendo dado de estranho. Falhas em `libvpx`, `libwebp` e afins
  já foram exploradas de verdade.
- Limite **antes** de decodificar: tamanho, resolução, camadas, taxa de quadros.
- Isole. O Chrome Remote Desktop põe WebRTC e codecs num processo quase sem direitos. [produto]
- *Fuzzing* nos leitores de pacote próprios.

## Captura e controle remoto

- Só começa com clique da pessoa, com a escolha do que mostrar. Aviso permanente enquanto dura.
- Prefira **janela** a tela inteira. Notificação é o vazamento mais comum.
- `SetWindowDisplayAffinity` esconde uma janela da captura no Windows. Use em senha e chave.
- **Controle é o computador inteiro.** Autorizar a cada vez; faixa sempre visível; corte que funcione com o app
  travado e a rede caída; prazo; registro de quem e quando, **nunca das teclas**.
- Quem decide é o app **do host**, com a identidade dada pela conexão, e não pelo que o convidado escreve.
- Golpe do falso suporte é o abuso nº 1 dessas ferramentas. O texto do pedido precisa dizer o que o outro vai poder fazer.

## Patentes

| Formato | Situação | Fonte |
|---|---|---|
| **Opus** | livre de royalties | [produto: Xiph] |
| **VP8, VP9, AV1, AV2** | livres pela AOMedia e Google; há grupos que contestam e cobram de grandes | [prática] |
| **H.264** | codificador ou decodificador: **sem cobrança nas primeiras 100.000 unidades por ano**; depois US$ 0,20 e 0,10 cada | [produto: Via LA] |
| **H.264, serviços de streaming** | tabela nova em 2026 para quem não tinha contrato, de US$ 100 mil a 4,5 milhões por ano, conforme o porte; há categoria de **jogo em nuvem** | [terceiro: Streaming Media] |
| **HEVC, VVC** | mais de um grupo cobra; regras diferentes | [prática] |

- **Codec do sistema ou da placa** (Media Foundation, NVENC, MediaCodec) costuma vir licenciado pelo fabricante, mas
  isso não cobre todo uso. Confirme.
- **OpenH264:** a licença paga pela Cisco vale para o **binário deles, baixado à parte** pela máquina da pessoa, que
  ela possa desligar, e com o aviso "OpenH264 Video Codec provided by Cisco Systems, Inc.". [produto] Compilar o
  código-fonte e embutir **não** leva essa cobertura.

## Licenças de código

| Licença | Pode entrar no Call (MIT, público)? | Exemplos |
|---|---|---|
| MIT, BSD, ISC, Apache 2.0 | sim, com o aviso | WebRTC, str0m, libvpx, dav1d, Opus, iroh, mediasoup |
| MPL 2.0 | sim, mantendo abertos os arquivos dela | |
| LGPL | com cuidado: ligação dinâmica e troca possível | FFmpeg na compilação padrão, GStreamer |
| **GPL** | não | x264, x265, OBS, Sunshine, Moonlight, Janus |
| **AGPL** | não, nem no servidor | RustDesk, SFU do Signal, TailRemote |

Ideia, protocolo e número publicado podem ser estudados. Quem leu o código GPL deve escrever o seu **a partir da
ideia**, sem o arquivo aberto ao lado.

Fontes: [bibliografia.md](bibliografia.md), N13, P3, P4, P11, P27, P54 a P56.
