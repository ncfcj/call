# O nome de login separado do nome público

Status: needs-triage
Prioridade: alta (segurança). Posição no backlog a definir na triagem.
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
