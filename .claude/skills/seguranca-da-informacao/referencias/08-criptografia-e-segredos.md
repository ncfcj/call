# 08. Criptografia e segredos

A criptografia quase nunca é quebrada. O que falha é o uso: chave no lugar errado, número repetido, conferência que não foi
feita.

## Qual ferramenta

| Quero | Use | No Rust | Não use |
|---|---|---|---|
| Guardar senha | Argon2id | `argon2` | SHA-256, MD5 |
| Cifrar dado com uma chave | AEAD: AES-256-GCM ou XChaCha20-Poly1305 | `aes-gcm`, `chacha20poly1305` | ECB; CBC sem autenticação |
| Provar que não mudou, com segredo comum | HMAC-SHA-256 | `hmac` + `sha2` | `sha256(segredo + texto)` |
| Provar quem fez, para o público | Ed25519 | `ed25519-dalek`, minisign | RSA de 1024, RSA PKCS#1 v1.5 novo |
| Combinar chave | X25519; híbrido com ML-KEM no TLS | `rustls` | Diffie-Hellman próprio |
| Derivar chaves de outra chave | HKDF, com rótulo por uso | `hkdf` | A mesma chave para tudo |
| Chave a partir de senha | Argon2id, depois HKDF | | Um hash simples |
| Identificar arquivo | SHA-256 ou BLAKE3 | `sha2`, `blake3` | MD5, SHA-1 |
| Número secreto | Gerador do sistema | `getrandom`, `rand::rng()` | hora, contador, `RandomState` |
| Proteger o caminho | TLS 1.3 (1.2 no mínimo) | `rustls` | TLS 1.0 e 1.1 |

[livros: L5, L6]

## Os erros que se repetem

1. **Repetir o nonce** com a mesma chave. No GCM revela a relação entre textos e permite forjar. O nonce de 12 bytes sorteado
   serve até ~2³² mensagens por chave; acima, contador ou XChaCha (24 bytes).
2. **Cifrar sem autenticar.** O atacante muda o texto sem ler. AEAD resolve, e o **contexto** (id da conta, versão) vai nos dados
   associados, para um texto cifrado não ser movido para outro lugar.
3. **Comparar com `==`.** O tempo conta quantos bytes batem. Use `verify_slice` ou `subtle`.
4. **Aceitar o algoritmo que a mensagem pede.** Fixe no código.
5. **Uma chave para dois fins.** Separe com HKDF e rótulos.
6. **Não conferir o certificado** "só para testar". `danger_accept_invalid_certs` não entra no repositório.
7. **Decifrar e só depois conferir.** A biblioteca AEAD certa não devolve nada se a marca não bate.
8. **Compactar segredo junto de texto do atacante** antes de cifrar: o tamanho conta o segredo.

## Três lugares de cifra

| | Protege de | Não protege de |
|---|---|---|
| **No caminho** (TLS, SRTP) | quem está na rede | o servidor e quem o invadir |
| **Em repouso** (disco, coluna) | disco roubado, cópia vazada | invasor no servidor ligado, que tem a chave |
| **De ponta a ponta** | o próprio servidor | o aparelho das pontas, e quem troca a chave |

Cifrar a cópia de segurança é barato e vale sempre. Cifrar coluna só ajuda se a chave **não** está ao lado do banco.

## Ponta a ponta

Difícil não é cifrar. É responder:

- **Quem garante a chave do outro?** Se o servidor entrega as chaves, ele pode entregar a dele. Precisa de um código de
  verificação que as pessoas comparem, ou de um registro público.
- Entrou alguém: lê o passado? Saiu alguém: a chave troca?
- Aparelho novo e aparelho perdido: e o histórico?
- Busca, moderação, notificação e prévia deixam de funcionar no servidor.

Padrões prontos: **MLS** (RFC 9420) para a chave do grupo, **SFrame** (RFC 9605) para mídia por SFU, Signal para conversa.
Desde março de 2026 toda chamada de voz e vídeo do Discord é cifrada de ponta a ponta, menos palcos; o texto não é, e a empresa
diz não ter plano. [doc: E9] É um bom retrato do custo: mídia é viável, histórico com busca não.

Sem isso, diga a verdade: "cifrado no caminho; o servidor consegue ouvir".

## TLS

- `rustls` com as raízes do sistema ou `webpki-roots`. Padrões bons, sem ajuste.
- Renovação **automática**, e alarme de vencimento. Certificado vencido deixou a Equifax 19 meses sem enxergar o tráfego.
  [incidente: I8]
- HTTP interno entre contêineres na mesma máquina é aceitável, com o pedido assinado. Saiu da máquina, TLS.
- WebRTC: a impressão digital do DTLS vem pela sinalização. Quem altera a sinalização troca a chave: a segurança da mídia é a da
  sinalização. [norma: N10]

## Pós-quântico

O risco de hoje é **gravar agora e abrir depois**, quando houver computador quântico. Isso atinge só o **sigilo** do que ainda
importará daqui a anos.

- **Troca de chave:** o híbrido X25519MLKEM768 já é a maioria. Mais de 70% do tráfego de navegador que chega à Cloudflare usa.
  [estudo: E8, 12/2026] Deixe a biblioteca em dia e confira se ele está ligado.
- **Assinatura:** nenhum navegador ou sistema confia ainda em certificado pós-quântico. [E8] Não há pressa para token e sessão.
- Chave que vive muitos anos dentro de app instalado (a do atualizador) é a mais difícil de trocar: planeje a troca antes de
  precisar ([10](10-apps-e-atualizacao.md)).

## Segredos

| Onde | Certo | Errado |
|---|---|---|
| Servidor | Arquivo 600 fora do repositório, um por serviço | No `compose.yaml`, na imagem |
| Esteira | Segredo do ambiente, só no passo que usa | No topo do workflow |
| App instalado | **Nenhum.** O que está no app é público | "Ofuscado" |
| PC de quem desenvolve | Gerenciador ou cofre do sistema | `.env` numa pasta sincronizada |
| Aparelho da pessoa | Cofre do Windows, Keystore, Keychain | Arquivo de texto |

- 32 bytes do gerador: `openssl rand -base64 32`.
- O programa **recusa subir** com segredo curto ou ausente.
- `Debug` que não imprime: escreva o `impl` à mão ou use `secrecy`. `#[derive(Debug)]` na configuração é vazamento esperando
  um log.
- Cada segredo tem: dono, onde é usado, como trocar, o que quebra. Teste a troca **antes** do incidente.
- Trocar sem parada: aceite o novo e o velho na conferência, assine com o novo, retire o velho.

**Vazou:** 1) troque; 2) veja o que ele alcançava e o que foi feito; 3) só então limpe. Apagar do git não desfaz: clones, forks e
robôs já leram. Exceção de ordem: se a **máquina** foi infectada, isole-a antes de revogar. Um dos vermes de 2026 vigiava o
token roubado e, ao perdê-lo, apagava a pasta da pessoa. [incidente: I2]

Fontes: L5, L6, N8, N10, E8, E9, G1, I2, I8.
