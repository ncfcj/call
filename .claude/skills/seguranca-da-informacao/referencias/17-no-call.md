# 17. No Call

O que já existe e **não pode regredir**, e o cuidado de cada função planejada. Visto no código público em 24/12/2026 (v0.30.1). Confira no código
antes de afirmar.

> **Regra deste arquivo.** O repositório é público. Falha real, suspeita ou proteção que falta **não entra aqui**, nem em issue, PR, commit ou
> CHANGELOG, antes de corrigida e publicada. Conte ao dono em particular. Também não entram IP público, segredo nem detalhe do Nexus, que é privado.

## Mapa

```
app Windows / Android ──HTTPS, WSS──> Cloudflare ──túnel──> server ──> Postgres
        │                                                     │ avisos assinados
        └──────────────── UDP cifrado (voz, tela) ───────> Nexus
GitHub (PR → CI → release assinada) ──> atualizador de cada app
```

**Fronteiras:** internet → server · server ↔ Nexus · outro participante → app · app comum → auxiliar com administrador · PR → esteira · release →
PC das pessoas.

**O mais valioso, em ordem:** a chave que assina o instalador · as contas que publicam · a sessão das pessoas · o controle do PC alheio ·
conversas, voz e tela · o IP e os horários de cada um.

## Proteções que existem

Mexeu num destes arquivos? A linha é o que o seu teste tem que continuar provando.

| Onde | O que garante |
|---|---|
| `server/src/access.rs` | Toda permissão passa por aqui. Quem não é membro recebe **404** |
| `server/src/auth/password.rs` | Argon2id; conta que não existe gasta o mesmo tempo; roda fora das threads de rede, e no máximo 4 por vez |
| `server/src/auth/jwt.rs` | Só HS256; 15 min; segredo de 32 bytes ou mais |
| `server/src/auth/refresh.rs` | 256 bits; só o SHA-256 no banco; reuso derruba a família; janela para resposta perdida |
| `server/src/auth/cookie.rs` | `HttpOnly`, `Secure`, `SameSite=Lax`, caminho `/auth` |
| `server/src/routes/mod.rs` | Origem conferida em toda rota e no WebSocket; corpo de 64 KB por padrão |
| `server/src/ws/ticket.rs` | Bilhete de uso único, 30 s, para abrir o WebSocket |
| `server/src/ws/hub.rs` | Encerrar a sessão fecha os WebSockets dela, e só os dela |
| `server/src/limit.rs` | Ritmo por IP (IPv6 por /64) e por usuário; IP do proxy só quando configurado |
| `server/src/trace.rs` | O log leva o **padrão** da rota, nunca a URL com ids |
| `server/src/config.rs` | Recusa subir mal configurado: segredo curto, cadastro aberto na internet |
| `server/src/routes/mod.rs` | `refuse_browsers`: pedido com `Origin` (de um site, pelo navegador) recebe 403 |
| `server/src/routes/sounds.rs` | Arquivo de usuário sai com `attachment`, `nosniff` e `sandbox` |
| avisos entre serviços | HMAC sobre o corpo |
| `desktop/src/update.rs` | Assinatura minisign conferida **antes** de instalar |
| `desktop/src/remote/admin.rs` | Só o controle pede administrador; canal local com conferência do processo **nos dois lados** |
| Android | Sessão com AES-GCM no Keystore, sem cópia na nuvem; atualização confere SHA-256 e a assinatura do Android |
| `.github/workflows/release.yml` | Quem compila não tem a chave; quem assina não compila o app |
| `Cargo.toml`, `deny.toml` | `unsafe` negado por padrão; avisos, licenças e origens conferidos na CI |
| `compose.yaml` | Banco sem porta publicada; entrada só pelo túnel |

**Segredos em uso:** cada um tem um uso só. Função nova que precise assinar ganha chave própria, ou um rótulo dentro do que é assinado.

## Regras do dono que tocam segurança

- Ninguém é deslogado sem pedir. Medida de segurança que encerre sessão **em massa** é decisão dele.
- A chamada só cai se a pessoa sair, fechar o app ou perder a internet. Revogar o acesso **por expulsão ou logout** é ação de pessoa, não
  ociosidade.
- Runner de casa só compila a `main`. PR roda nos runners do GitHub, porque o repositório é público.

## Funções planejadas

As specs ficam em `.scratch/`. Antes de implementar cada uma, faça as quatro perguntas do [02](02-modelar-ameacas.md).

| Função | O que mais pode dar errado | Leia |
|---|---|---|
| **E-mail e 2FA** | Código adivinhado por falta de limite; revelar quem tem conta; recuperar a conta pulando o segundo fator; troca de e-mail sem avisar o antigo; envio usado para importunar alguém | 04 |
| **Imagens no chat** | Bomba de decodificação, no server **e** em cada app; localização na foto; baixar sem ser membro; disco cheio | 06, 12 |
| **Arquivos no chat** | Programa disfarçado; servir como página; cota; conteúdo que fica depois de apagada a mensagem | 06 |
| **Links no chat** | Texto diferente do destino; `javascript:` ou `file:`; se houver prévia, SSRF e IP exposto | 06, 07 |
| **Personalizar com HTML** | XSS guardado, formulário falso, rastreio. Prefira opções prontas | 07 |
| **Quadro de áudios** | Arquivo de áudio malicioso; volume alto; repetição para incomodar | 06, 02 |
| **Controle remoto** (evoluções) | Golpe; alcance do processo elevado; tecla presa; área de transferência | 10 |
| **Assinatura do instalador** | Chave no mesmo lugar da compilação; sem plano de troca | 10, 11 |
| **iPhone** | Segredo fora do Keychain; perfis de instalação | `desenvolvimento-mobile` |

## Checklist de um PR do Call

- [ ] Rota nova usa `access.rs` e tem teste de quem é de fora, de expulso e sem sessão.
- [ ] Rota nova tem limite de ritmo e de corpo.
- [ ] Evento novo do WebSocket só vai a quem pode ver, **no momento do envio**.
- [ ] Tipo de resposta novo: algum campo mostra o que a tela não mostra?
- [ ] Texto novo de pessoa tem limite e passa pela limpeza de nomes.
- [ ] Migração: restrição no banco para o que "não pode acontecer".
- [ ] Log novo sem segredo, e-mail nem texto de mensagem.
- [ ] Mudou o atualizador, a chave ou o `release.yml`? Teste com assinatura errada e versão menor.
- [ ] `cargo deny check` e o diff do `Cargo.lock` lidos.
- [ ] A descrição do PR não ensina a atacar a versão que está no ar.
