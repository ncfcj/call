# O nome de login separado do nome público

Status: resolved (triada e entregue em 08/12/2026, v0.23.0)
Prioridade: alta (segurança).
Depende de: nada
Mexe com: `mensagens-privadas` (pedir amizade pelo nome), `perfil` (o `@username` no mini-perfil).

## Problema

Hoje o `username` é ao mesmo tempo:

- **o nome de login**, que, com a senha, é a credencial da conta;
- **o nome público**, mostrado como `@username` na conversa, na lista de amigos e nos membros, e
  usado para pedir amizade (`POST /friends/requests {username}`).

Quem vê o `@nome` de alguém já sabe metade da credencial dessa pessoa. Isso facilita:

- **ataque à senha dirigido:** tentar senhas vazadas em outros sites contra um login conhecido. O
  limite de login por IP (10, depois 1 a cada 6 s) atrasa, mas não impede quem usa vários IPs;
- **enumeração de contas:** o pedido de amizade diz se o nome existe, e o nome existente é um
  login válido.

## Objetivo

Dois nomes, com papéis separados:

- **Login** (privado): só a pessoa sabe; vai no `POST /auth/login` e não aparece em nenhuma
  resposta da API para outra pessoa.
- **Nome de usuário público** (`@nome`): o que aparece para os outros e serve para pedir amizade.
  Trocar o público não mexe no login, e vice-versa.

## A decidir na triagem

- **O que vira cada um nas contas que já existem.** Opções:
  - o `username` de hoje continua público, e cada pessoa cria um login novo na próxima entrada
    (um passo obrigatório depois do login com o nome antigo);
  - o `username` de hoje vira o login, e um público novo é gerado (ex.: o nome com um número) até
    a pessoa trocar. Mais simples, mas muda o `@` que os amigos conhecem.
- **Login por e-mail** em vez de um segundo nome? Abre a recuperação de senha, mas pede guardar
  e-mail (dado pessoal) e um serviço de envio.
- **Trocar o nome público:** de quanto em quanto tempo, e se o antigo fica reservado.
- **Pedido de amizade sem confirmar se o nome existe:** responder igual para nome inexistente e
  para pedido enviado, contra a enumeração.

## Muda o que já existe

- Banco: uma coluna nova (`login`, única) na tabela de usuários, com migration que preenche as
  contas atuais conforme a decisão acima.
- `POST /auth/register` e `POST /auth/login` passam a usar o login; o `User` do proto continua
  com o `username` público.
- Desktop e web: o cadastro pede os dois nomes, e a entrada pede o login. A web está congelada:
  decidir se ela recebe só o mínimo para continuar entrando.
- Os scripts de teste que cadastram robôs (`New-User` no `scripts/comum.ps1`) mandam os dois.

## Plano de testes

- Integração: nenhuma rota devolve o login de outra pessoa; o login com o nome público falha; o
  pedido de amizade pelo nome público funciona e pelo login não.
- A migration nas contas que já existem, com um banco de teste com usuários antigos.
- Funcional (`scripts/teste-nome-de-login.ps1`): cadastrar, entrar pelo login, pedir amizade pelo
  nome público e conferir que o login não aparece para o amigo.

## Comments

**Triagem (08/12/2026):**

- **Contas que já existem:** o `username` de hoje vira o login, e o nome público passa a ser o
  antigo com 4 algarismos (ex.: `nilton4821`, cortando o nome em 28 caracteres). Escolha do
  Nilton. Ninguém precisa fazer nada para continuar entrando.
- **Os nomes antigos ficam reservados** (tabela `retired_usernames`): ninguém novo os usa como
  nome público, para não se passar por quem os tinha. O login dessas contas continua sendo um
  nome que todos já viram; quem quiser fechar isso troca o login quando houver a tela para isso.
- **Sem login por e-mail** por enquanto: pede guardar e-mail e um serviço de envio.
- **Trocar o nome público (e o login)** fica para a feature `perfil`.
- **Pedido de amizade continua dizendo "não encontrado":** com o login separado, o nome público
  não é mais metade da credencial, e o aviso ajuda quem digitou errado.
- O login não pode ser igual ao próprio nome público. O cadastro com um login já usado responde
  409 (`conflict`), o que confirma que o login existe; o limite de cadastros por IP segura a
  enumeração.
- **Apps antigos:** o `POST /auth/login` aceita o campo `username` como login, então quem ainda
  não atualizou continua entrando. O cadastro pede o `login` e recusa o app antigo (422).
- **Web (congelada):** recebeu só o mínimo, o campo Login e o nome público no cadastro.
