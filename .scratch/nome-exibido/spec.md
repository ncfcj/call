# Trocar o nome, o `@`, o login e a senha

Status: resolved (reescrita e feita em 01/01/2027, a pedido do Nilton; o texto de 09/12/2026 está no git)
Item do backlog: 48
Depende de: nada. O login separado do `@` saiu na v0.23.0, e a aba Conta, com a troca de senha, na v0.34.0.

## Objetivo

Cada conta tem três nomes, e nenhum podia ser trocado depois do cadastro. Agora a própria pessoa troca os
três, e também a senha, em **Configurações > Conta** no Windows e em **Você > Conta** no Android.

| O quê | Único? | Quem vê | Para que serve |
| --- | --- | --- | --- |
| **Nome exibido** | não | todos | o nome do dia a dia: mensagens, membros, salas |
| **Nome de usuário (`@`)** | sim | todos | identificar sem dúvida e pedir amizade |
| **Login** | sim | só a pessoa | entrar, com a senha |
| **Senha** | | ninguém | entrar |

O cadastro deixa de pedir o nome exibido: a conta nasce com ele igual ao `@`.

## O que já existe

- **A troca de senha está pronta** desde a v0.34.0, no servidor e nos dois apps: pede a senha atual, tira os
  outros aparelhos da conta e avisa por e-mail. Nada a fazer nela.
- A aba Conta já tem o jeito de trocar uma coisa por vez (linha, botão "Trocar", formulário embaixo). Os
  três nomes usam o mesmo.
- O evento `USER_UPDATE`, do perfil, já leva a pessoa inteira a quem a vê.
- O cartão da pessoa e o resumo ao parar o mouse já mostram o `@` embaixo do nome.

## Regras

### Nome exibido

- De 1 a 32 caracteres depois da limpeza. Quem já tem um maior (o limite era 64) continua com ele até trocar.
- A limpeza junta espaços repetidos e tira o que não se vê: controles, quebras de linha, marcas de direção e
  caracteres de largura zero. Um efeito aceito: um emoji composto (👩‍💻) se separa nos que o formam.
- Não começa com `@`, para ninguém se passar pelo `@` de outra pessoa.
- No máximo 2 acentos soltos seguidos, contra o texto que invade as linhas vizinhas. E não pode ser só acento.
- Não pede senha: é como trocar a foto.
- Dois podem ter o mesmo nome. Quem tira a dúvida é o `@`.

### Nome de usuário (`@`)

- Pede a senha atual.
- **Uma troca a cada 30 dias.** A primeira é livre, também para quem ganhou um `@` com números na v0.23.0.
- **O `@` antigo fica guardado por 30 dias**: ninguém mais o usa nesse tempo. Depois, volta a ficar livre.
- **Os nomes reservados na v0.23.0** continuam fora do alcance dos outros para sempre, mas **o dono de cada
  um pode tê-lo de volta**. Como esse nome costuma ser o login da pessoa, e o `@` não pode ser igual ao login,
  ela troca o login antes. A tela diz isso.

### Login

- Pede a senha atual. Sem intervalo entre trocas, porque ninguém mais vê.
- Continua diferente do próprio `@`, e único.
- As sessões abertas continuam valendo. Ninguém é deslogado.
- Com e-mail na conta, chega um aviso, como na troca de senha.
- Na tela aparece pela metade (`ni***`), como o e-mail: a janela pode estar sendo transmitida.

### Todas

- 10 trocas por hora por conta, somando os três nomes. Passou disso, 429.
- As tentativas de senha errada contam no mesmo limite da entrada.

## Servidor

| Rota | Corpo | Resposta |
| --- | --- | --- |
| `PUT /users/@me/display-name` | `{display_name}` | `User`, e `USER_UPDATE` a quem vê a pessoa |
| `PUT /users/@me/username` | `{username, password}` | `User`, e `USER_UPDATE` a quem vê a pessoa |
| `PUT /users/@me/login` | `{login, password}` | `Account` |

- `GET /users/@me/account` passa a trazer o `login`. Nenhuma outra resposta o traz.
- `POST /auth/register`: `display_name` ausente ou vazio vira o `@`. Com ele (apps antigos), vale o que veio,
  limpo pelas mesmas regras.
- **Banco:** `users.username_changed_at`, nula até a primeira troca; em `retired_usernames`, `user_id` (de quem
  era) e `free_at` (quando volta a ficar livre; nula é nunca). A migration só acrescenta, e preenche o dono dos
  nomes da v0.23.0 pelo login, que até hoje ninguém conseguia trocar. O servidor anterior funciona com o banco
  novo.

## Apps

- **Cadastro:** sai o campo "Nome de exibição". A ajuda diz que o nome que os outros leem se escolhe depois.
- **Conta:** as linhas Nome exibido, Nome de usuário e Login antes de E-mail e Senha, cada uma com "Trocar".
- O nome novo aparece na hora em todo lugar, sem reconectar: também nas mensagens já carregadas e na chamada
  privada em andamento.

## Compatibilidade e ordem de publicar

Primeiro o servidor, depois os apps. O app antigo com o servidor novo continua igual. O app novo com o servidor
antigo não cadastra nem troca os nomes; o resto funciona.

## Fora

- Mostrar o `@` ao lado de dois nomes iguais no mesmo grupo. A spec antiga pedia; o cartão já tira a dúvida com
  o mouse parado na pessoa. Fica para quando incomodar.
- Apelido por grupo, histórico de nomes e aviso "Fulano mudou de nome" na conversa.

## Testes

- **`proto`:** a limpeza (espaços, invisíveis, direção, só invisíveis), 32 e 33 caracteres, `@` no começo,
  acentos empilhados.
- **Servidor:** cadastro sem nome exibido e com ele; cada troca com a resposta, o evento e quem o recebe; senha
  errada; nome em uso; o `@` antigo guardado e livre depois do prazo; os 30 dias; o nome da v0.23.0 só para o
  dono; entrar com o login novo e não com o antigo; sem sessão, 401; limite, 429; o login não vaza.
- **Migration:** contas de antes da v0.23.0 ficam donas do nome antigo.
- **Apps:** o formulário de cada nome, a aba que esquece o que foi digitado, o nome novo nas mensagens antigas e
  na chamada.
- **À mão, no Windows e no celular:** trocar os três nomes e ver o nome novo no outro aparelho sem reconectar.

## Comments

**Triagem (01/01/2027):** o Nilton pediu para especificar e já desenvolver. Os números (32 caracteres, 30 dias,
10 por hora) e a volta do nome antigo ao dono são escolhas do agente, fáceis de mudar.

**Feito (01/01/2027):** servidor, Windows 0.37.0 e Android 0.6.0. Falta o teste à mão nos aparelhos.
