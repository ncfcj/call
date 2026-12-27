# E-mail na conta, código por e-mail no login e sessões que não caem sozinhas

Status: ready-for-human (pronta no código em 26/12/2026; falta a conta no Resend e a chave no servidor)
Prioridade: alta (41; urgente e importante) — segurança da conta, e você pediu alta
Depende de: o ADR 0004 do envio de e-mail (issue 01 abaixo) e uma conta num serviço de envio.
Vai junto de: `nome-exibido/spec.md` (o cadastro e a aba Conta), `perfil/spec.md` (a aba Conta),
`nome-de-login/spec.md` (já entregue na v0.23.0; esta spec fecha o "sem login por e-mail" de lá).
Mexe com: `server/src/routes/auth.rs`, `server/src/auth/refresh.rs`, `server/src/auth/cookie.rs`,
`server/src/limit.rs`, `server/src/retention.rs`, `server/src/config.rs`, `crates/proto/src/auth.rs`,
`crates/api-client`, `desktop/src/main.rs` (telas de entrada), `deploy/wsl/` (os segredos do envio).

> Marcação: o que está como **[palpite]** é sugestão minha, sem confirmação do Nilton nem medição.
> Vale decidir na triagem.

## O pedido

1. O cadastro pede o e-mail, manda um código de confirmação e só deixa usar o app depois que o
   e-mail for confirmado.
2. A entrada aceita o e-mail ou o nome de login.
3. Quando a sessão acabar, entrar de novo pede a senha **e** um código mandado por e-mail (o
   segundo fator).
4. Revisar o tempo de sessão: de preferência, ninguém é deslogado sem pedir (pelo "Sair da conta"
   ou outro meio no app).

## Pergunta aberta: "login com o e-mail ou o username"

Desde a v0.23.0 cada conta tem **dois nomes**: o **login**, privado, que só serve para entrar, e o
**`@`** (o `username` no código), público e único. Esta spec lê "username" como **o login**: a
entrada aceita o login ou o e-mail, e **não** aceita o `@`.

O motivo: entrar pelo `@` desfaz a correção da v0.23.0. O `@` aparece para todo mundo, então ele
voltaria a ser metade da credencial (ver `nome-de-login/spec.md`, "Problema"). Com o código por
e-mail o risco cai, mas a senha volta a ficar exposta a quem tenta senhas vazadas contra um nome
conhecido, e cada tentativa certa manda um e-mail de código para a vítima.

**Confirmado pelo Nilton (09/12/2026):** "username" é o login privado. O `@` público não entra.

## O que existe hoje (conferido no código em 09/12/2026)

**Contas:** a tabela `users` tem `login`, `username` (o `@`), `display_name` e `password_hash`.
Não há e-mail, nem recuperação de senha.

**Sessão:**

| Peça | Como é hoje | Onde |
| --- | --- | --- |
| Access token (JWT HS256) | 15 min, só na memória do app | `server/src/auth/jwt.rs`, `ACCESS_TTL_SECS` |
| Refresh token | 256 bits aleatórios, só o SHA-256 no banco, num cookie `HttpOnly` em `/auth` | `server/src/auth/refresh.rs` |
| Validade do refresh | **30 dias a partir do último uso**: cada refresh cria um token novo com mais 30 dias | `REFRESH_TTL_DAYS = 30` |
| Rotação | cada refresh marca o token como usado e emite outro na mesma "família" (uma família por login) | `rotate` |
| Reuso | o mesmo token de novo depois de 10 s revoga a família inteira (sinal de roubo) | `REUSE_GRACE_SECS`, `classify` |
| Logout | revoga a família do cookie e apaga o cookie | `end_session` |
| Desktop | guarda o cookie no Cofre de Credenciais do Windows e o atualiza a cada mudança | `desktop/src/session.rs`, `sync_session` em `main.rs` |
| Abertura do app | troca o cookie salvo por uma sessão; sem rede, tenta de 5 em 5 s sem deslogar | `restore` em `main.rs` |
| Faxina | **nenhuma**: os tokens usados e vencidos ficam no banco para sempre | `server/src/retention.rs` só limpa mensagens e convites |

**Quando alguém é deslogado hoje sem pedir:**

1. **O app fica 30 dias sem abrir.** Com o app aberto o access token vence a cada 15 min e o
   refresh renova os 30 dias, então quem usa toda semana nunca cai.
2. **Reuso do refresh token.** Se o app gravar o cookie novo no cofre tarde demais (ex.: o app é
   fechado à força entre a resposta do refresh e o `sync_session`), a próxima abertura manda o
   cookie antigo, o servidor vê reuso e revoga a família. É raro, mas é a única queda "sem motivo"
   que dá para explicar pelo código.
3. **Fora do Windows** não há cofre, e a sessão dura só enquanto o app está aberto. (O app só é
   publicado para Windows.)
4. **Troca do endereço da API:** já resolvida pelo `load_or_move` (v0.17.2).

Não há limite absoluto de duração, nem revogação ao trocar a senha (não existe troca de senha).

## Objetivo

- Toda conta tem um **e-mail confirmado**, que serve para o código de entrada e para recuperar a
  conta.
- **Uma sessão aberta não cai sozinha**, a não ser por um motivo de segurança listado abaixo.
- **Toda sessão nova** (entrar depois de sair, num PC novo, ou depois que a sessão acabou) pede a
  senha e o código do e-mail.

## Sessões

### Regras novas

Recomendação: **sem prazo por tempo de uso, com prazo por tempo parado**, e longo.

| | Hoje | Proposto |
| --- | --- | --- |
| Access token | 15 min | igual (some sozinho e o app renova sem a pessoa ver) |
| Refresh parado | 30 dias | **365 dias** [palpite]; cada uso renova |
| Limite absoluto | nenhum | nenhum |
| Cookie `Max-Age` | 30 dias | igual ao refresh parado |

Por que manter um prazo por tempo parado em vez de "para sempre": um PC vendido, emprestado ou
perdido com o Call instalado continua entrando na conta. Um ano parado cobre férias e quem só usa
de vez em quando, e quem usa o app nunca chega perto. Se o Nilton preferir zero queda, o valor vira
uma configuração (`REFRESH_IDLE_DAYS`) e dá para pôr um número muito grande. [palpite]

### Quando a sessão acaba (lista fechada)

1. **A pessoa sai:** "Sair da conta" (só este aparelho) ou "Sair de todos os aparelhos" (novo, na
   aba Conta).
2. **A pessoa encerra uma sessão na lista de sessões** (novo, na aba Conta; ver abaixo).
3. **Troca ou recuperação de senha:** as outras sessões caem; a de quem trocou continua. Na
   recuperação ("Esqueci a senha"), todas caem.
4. **Troca do e-mail:** as outras sessões continuam. [palpite: trocar o e-mail já pede a senha e o
   código no endereço novo; derrubar tudo só incomoda]
5. **Reuso do refresh token** depois da janela de tolerância (roubo), como hoje.
6. **365 dias sem abrir o app.**
7. **Conta apagada** (quando existir).

Nada mais derruba uma sessão: nem atualizar o app, nem trocar o login ou o `@`, nem confirmar o
e-mail, nem a virada desta versão.

### Menos quedas por reuso

- **Desktop:** gravar o cookie novo no cofre **antes** de usar o access token que veio junto (hoje
  o `sync_session` roda depois do update do chat). Assim o cookie no cofre nunca fica para trás do
  que o servidor considera válido.
- **Servidor:** aumentar a tolerância de 10 s para **2 min** [palpite], e, dentro dela, devolver o
  token sucessor em vez de 401 quando o pedido vem com o mesmo token usado (o app que travou
  recebe a sessão de volta). Fora da janela, revoga a família como hoje.
  **Feito em 23/12/2026**, com mais uma regra, pedida pelo app Android: fora da janela, se o
  sucessor **nunca foi usado**, a resposta se perdeu; o servidor revoga esse sucessor e emite
  outro. O risco: um token velho roubado vale até o dono voltar. Quando ele volta, com o sucessor
  revogado, a família inteira cai, e o ladrão junto. O desktop (o item acima) ainda falta.

### Lista de sessões (aba Conta)

- Cada família de refresh ganha `created_at`, `last_used_at`, o nome do aparelho (o nome do PC que
  o app manda no login, ex.: "PC-SALA") e o IP do último uso, guardado truncado (`/24` no IPv4,
  `/48` no IPv6) [palpite], para não guardar o IP inteiro de ninguém.
- A aba mostra "Este aparelho" em cima e as outras com "último uso há 3 dias", cada uma com
  "Encerrar".
- Rotas: `GET /auth/sessions`, `DELETE /auth/sessions/{id}`, `POST /auth/logout-all`.

### Faxina

O `retention.rs` passa a apagar, junto do expurgo das mensagens, os refresh tokens vencidos ou
revogados há mais de 30 dias e os usados há mais de 30 dias. Os códigos de e-mail vencidos saem na
mesma passada.

## E-mail na conta

### Dados

- `users.email` (texto, até 254 caracteres) e `users.email_verified_at`. O e-mail é guardado como
  a pessoa digitou, sem espaços nas pontas; a busca e a unicidade usam `lower(email)` (índice
  único). Não tenta adivinhar apelidos (`+tag`, pontos do Gmail). [palpite]
- O e-mail é um dado pessoal: nunca aparece para outra pessoa, em nenhuma resposta da API, no log
  nem no LiveKit. Só o dono vê o dele, no `GET /users/@me` (campo novo só para o dono, como o
  login na spec do nome exibido).
- No log, quando precisar, só o id da conta. O endereço nunca, nem mascarado.
- Validação no `proto`: tem um `@`, as duas partes não vazias, o domínio com um ponto, sem espaços
  nem caracteres de controle, até 254 caracteres. A prova de que o e-mail existe é o código.

### Códigos

Uma tabela `email_codes` para todos os usos:

| Campo | Para quê |
| --- | --- |
| `id` | o "desafio" que o app manda de volta com o código |
| `purpose` | `signup`, `login`, `add_email`, `change_email`, `reset_password` |
| `user_id` ou `pending_signup_id` | de quem é |
| `email` | para onde foi |
| `code_hash` | HMAC-SHA-256 do código com um segredo do servidor (o `JWT_SECRET` ou um próprio) |
| `attempts` | tentativas erradas |
| `expires_at`, `used_at` | validade e uso único |

Regras [palpite nos números]:

- **6 algarismos**, gerados com o gerador seguro do `rand`.
- **Validade de 10 minutos.** Um código novo do mesmo propósito invalida o anterior.
- **5 tentativas por código.** Na quinta errada, o código morre e é preciso pedir outro.
- **Reenviar:** no mínimo 60 s entre um envio e outro, e no máximo 5 e-mails por hora para a mesma
  conta ou o mesmo endereço.
- Comparação do hash em tempo constante.
- O e-mail diz o código, para que serve, a validade, e "se não foi você, troque a senha" (no
  código de entrada).

A conta fica assim: errar o código 5 vezes em 5 códigos numa hora dá 25 chances em um milhão
(0,0025%); o limite por hora impede somar muito mais que isso.

### Por que código e não link

O app é desktop e a web está congelada. Um código de 6 algarismos é digitado na tela em que a
pessoa já está; um link pediria uma página web para receber o clique (e abriria o navegador, que
pode estar em outro aparelho). O mesmo código serve para tudo.

## Cadastro

### Fluxo

1. A pessoa preenche **Login**, **Nome de usuário (o `@`)**, **E-mail** e **Senha**
   (o nome exibido sai do cadastro pela spec `nome-exibido`; se aquela spec sair depois,
   o campo continua lá até ela).
2. `POST /auth/register` confere tudo, como hoje, e **não cria a conta ainda**: grava um
   **cadastro pendente** (`pending_signups`: login, `@`, nome exibido, e-mail, hash da senha,
   validade de 30 min) e manda o código. Responde **202** com o `challenge` e o e-mail mascarado
   (`ni***@ou***.com`).
3. O app troca para a tela "Confirme seu e-mail": o campo do código, "Reenviar código" (desligado
   por 60 s, com contagem) e "Corrigir o e-mail" (volta ao formulário preenchido).
4. `POST /auth/register/verify` com o `challenge` e o código: cria a conta com o e-mail já
   confirmado, abre a sessão e responde **201** com o `AuthResponse` de hoje. A pessoa entra direto
   no app, sem digitar a senha de novo.

Assim "só usa o app depois de confirmar" vale sem nenhum estado de meia conta no servidor: antes do
código, a conta não existe.

### Conflitos e enumeração

- **Login ou `@` já usados:** 409, como hoje (a triagem do `nome-de-login` aceitou isso por causa
  do limite de cadastros por IP). Conferido no passo 2 e de novo no 4, porque dois cadastros
  pendentes podem pedir o mesmo nome; quem confirmar primeiro leva.
- **E-mail já usado por outra conta:** **não** responde diferente. Devolve o mesmo 202, e o e-mail
  que vai para o endereço diz "alguém tentou criar uma conta no Call com este e-mail; se foi você,
  entre com ele ou use Esqueci a senha". Quem não é dono do e-mail não descobre que ele tem conta.
  O código digitado nesse caso nunca funciona (o app mostra "código inválido").
- **Cadastro pendente com um e-mail que não é seu:** não trava o dono. O pendente não reserva o
  e-mail, e some em 30 min.

### Compatibilidade

- O app v0.23 manda o cadastro sem e-mail e espera um 201 com a sessão. O servidor novo responde
  **422 "atualize o Call para criar conta"**. Como a atualização é silenciosa,
  isso afeta pouca gente.
- **Web (congelada):** o mínimo para não quebrar (campo de e-mail e a tela do código) ou o cadastro
  pela web desligado. [a decidir: recomendo desligar o cadastro na web e manter a entrada]
- **Scripts de teste:** o `New-User` de `scripts/comum.ps1` cadastra robôs. Com
  `EMAIL_MODE=log` (só em desenvolvimento, ver "Envio"), o código vai para o log e para uma rota
  de teste que só existe nesse modo, e o script o lê de lá.

## Entrada (login) com o código

### Fluxo

1. Tela de entrada: **"Login ou e-mail"** e **Senha**.
2. `POST /auth/login` com `{ login, password }`. O servidor decide pelo `@`: o login nunca tem `@`
   (só aceita `a-z 0-9 _ .`), então com `@` é e-mail, sem `@` é login.
3. Senha errada ou conta inexistente: 401 `invalid_credentials`, como hoje, rodando o Argon2 nos
   dois casos (o tempo não diz se a conta existe).
4. Senha certa e e-mail confirmado: **202** com `{ challenge, email_hint }`, e o código vai para o
   e-mail. Nada de sessão ainda.
5. Tela "Digite o código que mandamos para ni\*\*\*@ou\*\*\*.com", com "Reenviar código" e "Não
   recebi o e-mail" (que explica olhar o spam e, sem acesso ao e-mail, procurar o dono do
   servidor; ver "Recuperação").
6. `POST /auth/login/verify` com `{ challenge, code, device_name }`: abre a sessão e responde com o
   `AuthResponse`.

O `challenge` só sai depois da senha certa, então o código é sempre o segundo fator, nunca o
primeiro.

**Conta antiga sem e-mail confirmado:** senha certa abre a sessão direto, como hoje, e o app leva
para a tela obrigatória de adicionar o e-mail (ver "Contas que já existem").

### Limites e bloqueio

| O quê | Limite [palpite] | Hoje |
| --- | --- | --- |
| `POST /auth/login` por IP | 10, depois 1 a cada 6 s | igual |
| Senha errada por conta | 10 numa hora; depois, a conta só aceita senha a cada 1 min por 15 min, e manda um e-mail "muitas tentativas de entrar na sua conta" (um por hora) | nada |
| Código errado | 5 por código, 5 códigos por hora por conta | não existe |
| Pedidos de código (reenviar) | 60 s entre envios, 5 por hora por conta e por endereço | não existe |
| `POST /auth/register` por IP | igual a hoje (10, depois 1 a cada 30 s) | igual |
| Cadastros pendentes por endereço | 5 por hora | não existe |

**Sem bloqueio definitivo da conta.** Hoje o login é privado, então quem tenta não sabe o nome
certo; e com o código no e-mail a senha sozinha não entra. Um bloqueio duro deixaria qualquer um
que descobriu o login trancar o dono fora. O atraso por conta (acima) segura a força bruta sem
isso.

As respostas de limite são 429 com `retry_after`, como as de hoje.

### Compatibilidade

O app v0.23 espera o `AuthResponse` no 200 do login. Com o 202 ele mostraria um erro. Duas saídas:

- **A (recomendada):** o 202 só vai para quem manda `"two_factor": true` no pedido (o app novo
  manda). Sem o campo, o servidor responde **426 "atualize o Call"**. A atualização silenciosa já
  baixa a versão nova; quem estiver entrando com o app velho vê a mensagem e reabre.
- **B:** deixar o app antigo entrar sem código até uma data. Abre uma porta de fuga no 2FA; não
  recomendo.

## Contas que já existem (sem e-mail)

Nenhuma sessão é derrubada pela atualização.

- **Na primeira abertura do app novo**, já logada, a pessoa vê a tela **"Adicione seu e-mail"**:
  campo do e-mail, "Enviar código", depois o código. Só depois de confirmar ela chega ao app.
  Também tem "Sair da conta". [palpite: obrigatória e sem "depois", porque o grupo é pequeno e o
  pedido é "só usar o app com e-mail confirmado". A alternativa é um aviso com prazo, ex.: 14 dias,
  e só depois obrigatório]
- **Rotas:** `POST /users/@me/email` (`{ email }`, manda o código; sem senha, porque a pessoa já
  está numa sessão aberta e a conta não tem e-mail para perder) e `POST /users/@me/email/verify`
  (`{ challenge, code }`).
- **E-mail já usado por outra conta:** mesmo tratamento do cadastro (responde igual, e o e-mail
  avisa o dono).
- **Até confirmar:** a sessão continua valendo; a entrada nova (depois de sair ou de 365 dias
  parado) é só com a senha, e logo depois cai na mesma tela obrigatória. Não há recuperação de
  senha para essa conta.
- **No servidor:** o app é quem trava a tela, porque a sessão já existe. O servidor não recusa as
  rotas de quem não tem e-mail. [palpite: dá para recusar com 403 `email_required` depois de uma
  data, se alguém ficar num app velho de propósito; não parece necessário num grupo de amigos]

## Trocar o e-mail (aba Conta)

- A aba Conta (a mesma da spec `nome-exibido`) mostra o e-mail mascarado, com "Trocar".
- Trocar pede a **senha atual** e o e-mail novo; o código vai para o **novo**. Só depois de
  confirmar o novo, ele substitui o antigo.
- O endereço **antigo** recebe um aviso "o e-mail da sua conta foi trocado para ni\*\*\*@...; se
  não foi você, fale com o dono do servidor". [palpite: um link para desfazer pela web fica de
  fora, pela web congelada]
- Rotas: `PATCH /users/@me/email` (`{ password, email }`) e `POST /users/@me/email/verify`.

## Esqueci a senha (recuperação)

1. Na tela de entrada, "Esqueci a senha" pede o **login ou e-mail**.
2. `POST /auth/password/forgot` responde **sempre 202**, exista a conta ou não. Se existir com
   e-mail confirmado, o código vai para ele.
3. A pessoa digita o código e a senha nova: `POST /auth/password/reset` (`{ challenge, code,
   password }`).
4. Todas as sessões caem, a conta entra com a senha nova (abre uma sessão já com o código que
   acabou de digitar) e o e-mail recebe "sua senha foi trocada".

Para o `202` não revelar nada, o `challenge` devolvido é um id aleatório mesmo quando a conta não
existe; o código digitado contra ele só dá "código inválido".

A recuperação por e-mail é de um fator só (quem tem o e-mail troca a senha). É o padrão dos apps
desse tamanho; a defesa é o e-mail da pessoa ter a própria senha forte e o 2FA dele.

**Sem e-mail ou sem acesso a ele:** o dono do servidor resolve à mão. A issue 05 traz um comando
no `deploy/wsl/` (`call-admin redefinir-email <login>`) [palpite], que troca o e-mail e derruba as
sessões, para o dono rodar depois de confirmar quem é a pessoa por fora do app.

## Trocar a senha (aba Conta)

Não existe hoje e entra aqui, porque as sessões dependem dela: senha atual e senha nova; as
outras sessões caem; o e-mail recebe "sua senha foi trocada". Rota `PATCH /users/@me/password`.

## Envio de e-mail (vira o ADR 0004)

O servidor roda no PC do Nilton, num Docker do WSL, atrás do Cloudflare Tunnel, numa internet de
casa. O domínio (`callserver.com.br`) está no Cloudflare.

### Opções

| | A: servidor de e-mail próprio (Postfix no PC) | B: serviço de envio por API HTTPS (recomendado) | C: SMTP de um e-mail pessoal (Gmail/Outlook) |
| --- | --- | --- | --- |
| Sai da internet de casa? | Precisa da porta 25 de saída, **bloqueada nas operadoras residenciais do Brasil desde 2013** (gerência da porta 25, CGI.br/Anatel) | Sim: HTTPS na 443, que o PC já usa | Sim, pela 587 |
| Chega na caixa de entrada? | Mal: IP residencial dinâmico, sem DNS reverso, costuma estar nas listas de bloqueio (ex.: a PBL do Spamhaus) | Bem: IPs com reputação, SPF/DKIM/DMARC no domínio | Razoável, mas o remetente é o e-mail pessoal do Nilton |
| Segredo | nenhum externo | uma chave de API | a senha de app da conta pessoal, que dá acesso à caixa dele |
| Custo | zero | grátis no volume do Call (dezenas de e-mails por mês) | zero |
| Manutenção | alta (filas, rejeições, listas) | baixa | baixa, mas o provedor pode bloquear o envio automatizado |

Só a B serve de fato. Entre os serviços (números das páginas de preço e de uma comparação
de 2026; conferir de novo no cadastro):

| Serviço | Grátis | Observação |
| --- | --- | --- |
| **Resend** | 3.000 e-mails/mês (100/dia) | API simples e SMTP; domínio verificado por DNS. **Recomendado** [palpite] |
| Brevo | 300 e-mails/dia | SMTP e API |
| Amazon SES | US$ 0,10 por mil; começa numa "sandbox" de 200/dia até pedir liberação | Mais barato em volume, mais trabalho para abrir a conta |
| Cloudflare Email Service | só para endereços verificados no plano grátis; envio para qualquer um pede o Workers Paid (US$ 5/mês, 3.000/mês incluídos) | Em beta; o domínio já está lá, mas é pago para o nosso caso |
| SendGrid | sem plano grátis desde 2025 | descartado |

### Recomendação

- **Resend**, por API HTTPS ou SMTP na 587/465 (os dois saem pela internet de casa). O código do
  servidor fala **SMTP com TLS** (crate `lettre`), não a API de um serviço: assim trocar para o
  Brevo ou o SES é só mudar as variáveis. [palpite: a API HTTPS evita depender da 587 liberada; se
  a 587 estiver bloqueada no provedor do Nilton, troca para a API]
- Remetente num subdomínio, `nao-responda@avisos.callserver.com.br` [palpite], para a reputação do
  envio não se misturar com o domínio principal.
- No Cloudflare (DNS do domínio): os registros **SPF** e **DKIM** que o serviço indicar, e um
  **DMARC** começando em `p=none` com relatório, passando a `p=quarantine` depois de algumas
  semanas sem falhas.
- O envio é **assíncrono**: a rota grava o código e põe o e-mail numa fila em memória (um
  `tokio::mpsc` com uma tarefa que envia e tenta 3 vezes com espera); a resposta não espera o
  serviço. Se o envio falhar de vez, fica no log (`error`, só o id da conta e o propósito), e a
  pessoa usa "Reenviar".
- Textos em português, só texto puro mais uma versão HTML simples sem imagens externas nem links
  rastreados (desligar o rastreio de cliques e aberturas no serviço).

### Segredos

- Variáveis novas no `~/call-env/call.env` do PC servidor (o mesmo arquivo do `JWT_SECRET`, só o
  dono lê): `EMAIL_MODE` (`smtp` ou `log`), `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`,
  `SMTP_PASSWORD`, `EMAIL_FROM` e `EMAIL_CODE_SECRET` (32 bytes aleatórios, para o HMAC dos
  códigos; separado do `JWT_SECRET` para poder girar um sem o outro).
- Entram no `deploy/wsl/call.env.example` e no `deploy/call.env.example` como `PREENCHA`; **nunca
  no git**, no chat nem no log. O `Config` recusa subir com `EMAIL_MODE=smtp` faltando alguma.
- `EMAIL_MODE=log` só em desenvolvimento: escreve o código no log em vez de enviar. O `Config`
  recusa `log` com `COOKIE_SECURE=true`, que só fica desligado em desenvolvimento sem HTTPS.
- A chave do serviço é só de envio (no Resend, a permissão "Sending access" restrita ao domínio).
- Girar a chave: criar uma nova no serviço, trocar no `call.env`, reiniciar o contêiner, apagar a
  antiga. Fica escrito no `deploy/wsl/LEIA.md`.

## API (resumo)

| Rota | Corpo | Resposta |
| --- | --- | --- |
| `POST /auth/register` | `+ email` | 202 `{ challenge, email_hint }` |
| `POST /auth/register/verify` | `{ challenge, code, device_name }` | 201 `AuthResponse` |
| `POST /auth/login` | `{ login, password, two_factor: true }` (login aceita e-mail) | 202 `{ challenge, email_hint }`; 200 `AuthResponse` só para conta sem e-mail |
| `POST /auth/login/verify` | `{ challenge, code, device_name }` | 200 `AuthResponse` |
| `POST /auth/code/resend` | `{ challenge }` | 202, ou 429 `retry_after` |
| `POST /auth/password/forgot` | `{ login }` | sempre 202 `{ challenge }` |
| `POST /auth/password/reset` | `{ challenge, code, password }` | 200 `AuthResponse` |
| `POST /users/@me/email` | `{ email }` (só sem e-mail confirmado) | 202 `{ challenge }` |
| `PATCH /users/@me/email` | `{ password, email }` | 202 `{ challenge }` |
| `POST /users/@me/email/verify` | `{ challenge, code }` | 200 `User` do dono |
| `PATCH /users/@me/password` | `{ password, new_password }` | 204 |
| `GET /auth/sessions` | | lista das sessões |
| `DELETE /auth/sessions/{id}` | | 204 |
| `POST /auth/logout-all` | | 204 |

O `GET /users/@me` ganha `email` (mascarado não; é o dono) e `email_verified`, só para o dono.

## Fora do escopo

- App autenticador (TOTP), chaves de segurança e passkeys. Ficam para depois, se o código por
  e-mail incomodar.
- "Confiar neste aparelho por N dias": com sessões longas, o código só aparece em entrada nova.
- Login pelo `@` público (ver a pergunta aberta).
- Notificações por e-mail de mensagens ou de amizade.
- Apagar a conta.
- Mudanças na web além do mínimo decidido na triagem.

## Plano de testes

**Unidade (`proto` e servidor):**

- validação do e-mail (aceita `a@b.co`, recusa sem `@`, sem ponto no domínio, com espaço, com 255
  caracteres);
- o "login ou e-mail" escolhe a coluna pelo `@`;
- a máscara do e-mail (`nilton@outlook.com` → `ni***@ou***.com`; partes curtas);
- o código: 6 algarismos, o HMAC confere, o código errado e o vencido falham, a 5ª tentativa
  errada mata o código, um código novo mata o anterior;
- o `classify` do refresh com a janela de 2 min e o sucessor devolvido dentro dela;
- o `Config` recusa `EMAIL_MODE=smtp` sem as variáveis e `log` com `COOKIE_SECURE=true`.

**Integração (`server/tests/`, com `EMAIL_MODE=log` e um coletor de e-mails em memória):**

- cadastro: 202, nenhuma conta antes do código, 201 e sessão depois; código errado não cria nada;
- cadastro com e-mail de outra conta responde igual e manda o aviso ao dono, sem código válido;
- dois cadastros pendentes com o mesmo login: o segundo a confirmar leva 409;
- entrada pelo login e pelo e-mail; o `@` público não entra;
- senha errada não manda e-mail; senha certa manda; sem o código não há sessão;
- os limites: 6º código numa hora, reenviar antes de 60 s, 11ª senha errada na hora;
- o app antigo (sem `two_factor`) recebe 426 no login e 422 no cadastro;
- conta sem e-mail entra só com a senha e consegue adicionar e confirmar o e-mail;
- trocar o e-mail pede a senha, manda o código ao novo e o aviso ao antigo;
- esqueci a senha: 202 para conta inexistente; com o código, todas as sessões caem;
- trocar a senha derruba as outras sessões e mantém a atual;
- lista de sessões, encerrar uma e sair de todas;
- nenhuma resposta para outra pessoa traz o e-mail; o log não traz o e-mail nem o código;
- a faxina apaga tokens e códigos velhos e deixa os válidos.

**Desktop:**

- o cookie vai para o cofre antes do access token ser usado;
- as telas: código, reenviar com contagem, adicionar e-mail obrigatória, esqueci a senha.

**Funcional (`scripts/teste-email-2fa.ps1`):** cadastrar com código, sair, entrar pelo e-mail com
código, trocar a senha numa sessão e ver a outra cair, e reabrir o app sem pedir código.

**Manual, uma vez, no PC servidor:** um e-mail real para Gmail e Outlook, conferindo que chega na
caixa de entrada e que o cabeçalho mostra SPF, DKIM e DMARC `pass`.

## Issues (a quebrar depois da triagem)

1. **ADR 0004 e o envio:** escolher o serviço, criar a conta, os registros DNS no Cloudflare, as
   variáveis no `call.env`, o `Mailer` com `lettre` e o modo `log`. Com o Nilton (a conta e o DNS
   são dele).
2. **Sessões (servidor e desktop), sem depender do e-mail:** 365 dias parado, a janela de reuso de
   2 min com o sucessor, o cofre antes do token, a faxina. Pode sair antes de todo o resto, e já
   atende o "não deslogar".
3. **E-mail na conta (servidor):** colunas, `email_codes`, `pending_signups`, cadastro com código,
   adicionar e trocar o e-mail, limites.
4. **Entrada com código (servidor):** login por e-mail, o 202 com o desafio, o 426 para app
   antigo, o atraso por conta.
5. **Recuperação e senha (servidor):** esqueci a senha, trocar a senha, o comando do dono.
6. **Desktop:** as telas de código, cadastro com e-mail, "Adicione seu e-mail" obrigatória,
   esqueci a senha, e na aba Conta o e-mail, a senha e a lista de sessões.
7. **Web (congelada):** o mínimo decidido na triagem.

A ordem sugerida é 2, 1, 3, 4, 6, 5, 7: a 2 resolve a queda de sessão sozinha, e a 1 tem passos do
Nilton que podem andar em paralelo.

## Perguntas para a triagem

1. "Username" na entrada é o **login** (recomendado) ou o `@` público?
2. Contas antigas: tela de e-mail **obrigatória já** (recomendado) ou aviso com prazo?
3. Prazo de sessão parada: **365 dias** (recomendado), outro número, ou nenhum?
4. Serviço de envio: **Resend** (recomendado), Brevo ou SES? E o remetente
   `nao-responda@avisos.callserver.com.br`?
5. Web: desligar o cadastro e manter só a entrada com código (recomendado), ou o mínimo completo?

## Comments

**Triagem (09/12/2026), respostas do Nilton às perguntas acima:**

1. "Username" na entrada é o **login privado**. O `@` público não serve para entrar.
2. Contas antigas: a tela "Adicione seu e-mail" é **obrigatória já** na primeira abertura do app
   novo, sem deslogar ninguém.
3. Aceitas as recomendações: **365 dias** de sessão parada, sem limite absoluto; envio pelo
   **Resend** com o remetente `nao-responda@avisos.callserver.com.br`; na **web**, o cadastro é
   desligado e fica só a entrada com o código.

Os demais números marcados como [palpite] (validade e tentativas do código, limites, janela de
reuso de 2 min) ficam como estão até alguma medição ou reclamação pedir outros.

**Revisão antes de programar (26/12/2026).** O que mudou no Call desde a triagem, e o que muda aqui:

1. **Web:** foi removida (PR 204). A issue 07 passa a ser as telas do **app Android**, que cadastra e
   entra pela mesma API.
2. **Envio:** a API HTTPS do Resend no lugar do SMTP. O servidor já tem o `reqwest`, então não entra
   dependência nova, e nada depende da porta 587. Trocar de serviço é trocar uma função.
3. **Segredos:** só a `RESEND_API_KEY` é nova. O HMAC dos códigos deriva do `JWT_SECRET` com um
   rótulo próprio, como o do sucessor do refresh token. Sem a chave, o servidor sobe e tudo funciona
   como antes, sem e-mail: publicar o servidor não depende da conta no Resend.
4. **Limite por conta no login:** já existe desde o PR 206 (10, depois 1 a cada 30 s). Fica ele.
5. **Issue 02 (sessões):** feita, com 365 dias parado, a faxina e o cofre do Windows gravado antes de
   a sessão nova ser usada. A janela de 2 min saiu em 23/12. A lista de sessões vai com a aba Conta.

**Entregue (26/12/2026): 03 a 07, mais a lista de aparelhos.** O que ficou diferente do texto acima:

1. **Um só `POST /auth/verify`** para o cadastro e a entrada: o desafio já diz para que serve.
2. **Um código novo não mata o anterior de outro pedido.** Se matasse, quem soubesse a senha impediria o
   dono de entrar, só pedindo códigos. Cada desafio tem as suas 5 tentativas por envio, e o limite de envios por conta
   segura o total de palpites.
3. **8 algarismos na senha esquecida**, porque ali ninguém provou nada antes.
4. **As sessões ficam em `/users/@me/sessions`**, mostram o nome do aparelho e o último uso, e não guardam o IP.
5. **Os e-mails não levam texto de ninguém** (nem o nome da conta), para o cadastro não virar um jeito
   de mandar recado a um estranho.
6. **Sem script de teste no Windows:** o mesmo caminho está em `server/tests/email.rs`, em
   `crates/api-client/tests/session.rs` e em `crates/mobile/tests/app.rs`.

**Falta, com o Nilton:** o passo a passo do `deploy/wsl/LEIA.md`, seção 3.13. A ordem é servidor no ar, apps
publicados e só então a chave. Um e-mail real para Gmail e Outlook fecha a issue 01.
