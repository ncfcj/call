# 06. Arquivos

Conteúdo: o que muda · envio e retomada · pedaços · integridade · baixar · velocidade · ponto a ponto · sincronizar ·
ferramentas · arquivo no chat · segurança.

## O que muda

Arquivo não tem prazo e não aceita falha. As perguntas são: **chegou inteiro? dá para continuar de onde parou? quem
paga o disco e a banda?** Congestionamento, janela e perda do TCP estão na `fundamentos-de-rede`.

## Envio e retomada

| Tamanho | Jeito | Por quê |
|---|---|---|
| Até ~10 MB | um `POST` com o corpo bruto, gravado em fluxo | recomeçar custa pouco |
| 10 MB a 1 GB | envio **retomável** em pedaços | uma queda aos 95% não pode custar tudo |
| Acima disso | direto ao armazenamento, em partes paralelas | o seu servidor sai do caminho |

[prática]

**Retomável, em três passos:** criar (o servidor devolve um endereço), mandar pedaços com a posição, e, depois de uma
queda, **perguntar até onde chegou**. Nunca confie na posição que o cliente acha que tem.

| Opção | Situação |
|---|---|
| **tus** | protocolo aberto e estável, com clientes e servidores prontos |
| **Envio retomável do HTTP** | `draft-ietf-httpbis-resumable-upload-16`, de 11/2026. Mesmo desenho: `Upload-Offset`, `Upload-Complete`, `PATCH` para somar, `HEAD` para perguntar, resposta provisória `104`, `409` se a posição não bate. [rascunho] |
| **S3 em partes** | 5 MiB a 5 GiB por parte, até 10.000 partes, objeto de até 48,8 TiB; recomendado desde 100 MB. [produto] R2, MinIO e outros seguem o formato |

- **URL assinada:** o servidor autoriza, o cliente manda direto ao armazenamento. Limite tamanho, tipo e prazo na assinatura.
- **Limite do caminho:** a Cloudflare corta o corpo em 100 MB nos planos Free e Pro, 200 no Business. [produto] Com
  pedaços menores que isso, o arquivo inteiro pode ser maior.
- **Envio abandonado:** apague o pedaço pendente por prazo. Senão o disco enche sem dono.

## Pedaços

| Tamanho | Ganha | Perde |
|---|---|---|
| Pequeno (16 a 128 KiB) | pouca coisa a refazer, várias fontes | mais hash, mais índice |
| Médio (1 a 8 MiB) | equilíbrio para HTTP | |
| Grande (16 MiB ou mais) | menos pedidos | queda cara |

- Janela mínima para encher o cano: `banda × RTT`. A 100 Mbps com 100 ms, 1,25 MB no ar. [conta] Mandar um pedaço e
  esperar resposta, com pedaço menor que isso, desperdiça a rede.
- O Syncthing escolhe a potência de 2, de 128 KiB a 16 MiB, que dê menos de 2.000 blocos. [produto] Boa regra para copiar.
- **Corte pelo conteúdo** (CDC): a borda depende dos bytes, então inserir algo no começo não muda todos os pedaços. O
  FastCDC é ~10 vezes mais rápido que o Rabin clássico, com quase o mesmo ganho. [estudo] Serve a cópia de segurança e
  sincronização; em anexo de chat não vale o trabalho.

## Integridade

- **SHA-256** do arquivo inteiro, calculado enquanto grava. Confere, deduplica e nomeia.
- **Árvore de hashes** quando há várias fontes ou arquivo enorme: valida cada pedaço ao chegar. O BitTorrent v2 usa
  SHA-256 com folhas de 16 KiB, uma árvore por arquivo: um pedaço estragado custa 16 KiB e revela quem mandou.
  [produto]
- **BLAKE3** é uma árvore por dentro, usa todos os núcleos e valida em fluxo. É a base do `iroh-blobs`. [produto]
- CRC e MD5 pegam acidente, não ataque.
- Grave num temporário, confira, e só então **renomeie**. Ninguém pode baixar meio arquivo.

## Baixar

- `Range` para retomar e pular; `ETag` com `If-Range` para não juntar pedaços de versões diferentes. [norma: RFC 9110]
- Vídeo dentro do chat precisa de `Range` e do índice no começo do arquivo (`moov` na frente, `-movflags +faststart` no ffmpeg).
- Arquivo que não muda: nome pelo conteúdo e cache eterno.

## Velocidade

- **Uma conexão TCP** perde rendimento com distância e perda. Várias em paralelo ajudam, e tiram banda dos vizinhos.
- **BBR** no emissor ajuda em caminho longo com perda.
- **FASP** (Aspera, IBM): UDP com controle pelo atraso e pedido só do que se perdeu; enche o cano em qualquer
  distância. Fechado e pago. [terceiro] Entre continentes compensa; em casa, não.
- **LEDBAT** (RFC 6817) e semelhantes cedem a vez: bom para cópia em segundo plano. **Um envio de arquivo no meio da
  chamada é a causa clássica de voz picotada.** Limite a taxa do envio enquanto há chamada.
- **Compactar:** zstd no nível 3 é barato. Não compacte de novo JPEG, MP4 ou ZIP.

## Ponto a ponto

| Ferramenta | Como acha o outro | Sem conexão direta | Destaque |
|---|---|---|---|
| **BitTorrent** | tracker, DHT | outras fontes | quanto mais gente, mais rápido |
| **Magic Wormhole, croc** | código curto falado | retransmissor, já cifrado | código de 16 bits, uso único: 1 chance em 65.536 por tentativa [produto] |
| **LocalSend** | rede local | não há | simples, sem internet |
| **Syncthing** | descoberta pública e local | retransmissor | sincroniza pastas, TLS 1.3 |
| **iroh** (Rust) | chave pública | retransmissor cifrado | QUIC com travessia de NAT; MIT ou Apache; versão 1.7 em 12/2026 [produto] |
| **WebRTC, canal de dados** | sinalização do app | TURN | funciona no navegador |

- **O truque do código curto** é o PAKE: uma senha fraca vira chave forte, e o atacante só tem uma tentativa por
  código. O TeamViewer usa a mesma ideia (SRP). [produto]
- **Preço do P2P:** os dois precisam estar com o app aberto, o IP de um aparece para o outro, e quem tem subida lenta
  trava os dois. Para chat, o servidor no meio é melhor: o outro baixa quando quiser.

## Sincronizar

- **rsync:** compara blocos por um hash barato que desliza e confirma com um forte; manda só a diferença. Ótimo para
  arquivo grande que mudou pouco.
- **Dois editaram:** guarde os dois (`arquivo (conflito)`). Escolher sozinho perde trabalho.
- Quem decide a versão é o contador de cada aparelho, não a hora do relógio.

## Como os chats fazem

| | Limite | Observação |
|---|---|---|
| **Discord** | grátis 20 MB desde 08/2026 (era 10); Nitro Basic 50 MB; Nitro 1 GB [produto] | link para fora do app vence em 24 h, para conter malware e uso como hospedagem [terceiro: Engadget] |
| Mensageiros em geral | dezenas de MB a 2 GB | o app comprime foto e vídeo antes [prática] |

Lições: **reduza a imagem no aparelho de quem envia**, gere miniatura, separe imagem (barata, dura mais) de arquivo
(caro, vence), e assine os links.

## Segurança

Resumo da OWASP: lista de tipos permitidos quando o produto deixa; não confiar no `Content-Type`; nome gerado pelo
servidor; limite de tamanho; só quem tem permissão envia; guardar fora da pasta servida; antivírus se houver público.
[norma da área]

Mais, para chat:
- Entregue com `Content-Disposition: attachment` e `X-Content-Type-Options: nosniff`, de preferência em outro domínio.
- Se **abrir** a imagem no servidor, limite pixels antes de decodificar: um PNG pequeno pode virar gigabytes. ZIP, idem.
- Refazer a imagem apaga localização e truques escondidos.
- Cota por pessoa e no total, com aviso antes de encher.

Fontes: [bibliografia.md](bibliografia.md), N15, N16, A9, P13, P44 a P53.
