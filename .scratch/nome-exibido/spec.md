# Nome exibido personalizável

Status: needs-triage
Prioridade: média (9; importante, não urgente) — junto do `perfil`, com a mesma rota, o mesmo evento e a mesma aba
Depende de: nada. O login separado do `@` já saiu na v0.23.0 (`nome-de-login/spec.md`).
Vai junto de: `perfil/spec.md`. Usa a mesma rota de edição, o mesmo evento `USER_UPDATE` e a
mesma aba das Configurações; o estilo do nome do perfil é aplicado sobre o nome exibido.

## Objetivo

Cada conta tem três nomes, com papéis separados:

| Nome | Único? | Quem vê | Para que serve |
| --- | --- | --- | --- |
| **Login** | sim | só a pessoa | entrar, com a senha |
| **`@` (nome de usuário)** | sim | todos | identificar a pessoa sem ambiguidade e pedir amizade |
| **Nome exibido** | **não** | todos | o nome do dia a dia nas mensagens, na lista de membros e na voz |

O que muda com esta spec:

- **Cadastro:** pede só o login, o `@`, a senha e o convite. O campo "Nome de exibição" sai.
- **Primeiro acesso:** a conta nova nasce com o nome exibido igual ao `@`.
- **Configurações → Conta:** um campo "Nome exibido" que a pessoa troca quando quiser.

## O que já existe (v0.23.0)

Conferido no código em 09/12/2026, para não especificar de novo:

- O cadastro do desktop (`desktop/src/main.rs`, `auth_view`) já pede **Login**, **Nome de
  usuário (o @ que os outros veem)**, **Nome de exibição**, senha e convite. O login não pode ser
  igual ao `@`, e os dois são únicos.
- O nome exibido já existe: coluna `users.display_name` (1 a 64 caracteres, desde a migration
  `init`), campo `display_name` no `User` do proto e no `RegisterRequest`. O servidor só faz
  `trim` e confere o tamanho (`validate_display_name`).
- **Não existe** nenhuma rota para trocar o nome exibido, o `@` ou o login depois do cadastro. A
  aba Conta das Configurações só mostra o nome exibido, o `@` e o botão "Sair da conta".
- Contas de antes da v0.23.0: o `@` antigo virou o login e o `@` novo ganhou 4 algarismos
  (`nilton4821`). O nome exibido delas não mudou.

Ou seja: a parte do pedido "o cadastro pede o login e o @" já está pronta. O trabalho novo é
tirar o nome exibido do cadastro, criar a edição e cuidar de onde cada nome aparece.

## Cadastro

- **Desktop:** os campos ficam Login, Nome de usuário (o `@`), Senha e Código de convite. O texto
  de ajuda passa a ser: "Só você sabe o login. Os outros veem o seu @ e o nome exibido, que você
  pode mudar depois nas Configurações." [palpite no texto]
- **Servidor (`POST /auth/register`):** `display_name` vira opcional (`#[serde(default)]`). Vazio
  ou ausente, o servidor grava o `@` já normalizado como nome exibido.
- **Compatibilidade:** o app v0.23 ainda manda `display_name`. O servidor aceita e usa o que veio,
  passando pelas mesmas regras da edição. Assim ninguém com o app antigo é recusado. [palpite: a
  alternativa é ignorar o que o app antigo manda e usar sempre o `@`]
- **Web (congelada):** continua mandando o nome de exibição do formulário dela, que é aceito. Não
  precisa mudar.
- **Scripts:** o `New-User` de `scripts/comum.ps1` continua funcionando; um teste novo cadastra sem
  `display_name`.

## Contas que já existem

**Recomendação:** cada uma fica com o nome exibido que já tem. Elas o escolheram no cadastro, e
nas contas migradas na v0.23.0 o nome exibido é justamente o que os amigos reconhecem, enquanto o
`@` novo (`nilton4821`) é estranho. Copiar o `@` para o nome exibido trocaria "Nilton" por
"nilton4821" na tela de todo mundo.

O "primeiro acesso igual ao `@`" vale, então, só para as contas criadas depois desta mudança. Não
há migration de dados. [a decidir na triagem]

## Editar o nome exibido (Configurações → Conta)

**Na tela:**

- No topo da aba Conta: o campo **Nome exibido**, preenchido com o atual, um botão **Salvar** e,
  embaixo, o `@` em cinza ("Os outros também veem o seu @, que é único").
- Também na aba Conta, só para a pessoa: o **Login**, com o aviso "Só você vê". [palpite: hoje o
  login nunca volta do servidor; mostrar pede devolvê-lo no `GET /users/@me`, só para o dono]
- Salvar fica desligado com o campo igual ao atual ou inválido, e o erro aparece embaixo do campo,
  com a mesma regra do servidor (a função fica no `proto`).
- Depois de salvar, o nome muda na hora na própria tela, sem reconectar.
- Quando a aba "Perfil" do `perfil` existir, o nome exibido aparece também na prévia do
  mini-perfil, com o estilo. A edição continua na aba Conta. [palpite: dá para mover tudo para a
  aba Perfil; deixei na Conta porque foi o que você pediu]

**No servidor:**

- A rota é a do perfil: `PATCH /users/@me/profile`, com `display_name` opcional ao lado de
  `about` e do estilo do nome. Campo ausente não muda nada. Se esta spec sair antes do perfil, a
  rota nasce só com o `display_name`.
- Responde com o `User` atualizado e manda o `USER_UPDATE` (o mesmo evento do perfil) a todas as
  conexões da própria pessoa, aos membros dos servidores em comum e aos amigos (inclusive com
  pedido pendente).
- Limite de frequência: 10 trocas por hora por conta. [palpite]
- Sem histórico de nomes nesta fase.

**Regras do nome exibido** (no `proto`, usadas no client e no servidor):

- Tira os espaços das pontas e junta espaços repetidos num só.
- Remove os caracteres de controle, as quebras de linha, os de direção bidi (`U+202A`–`U+202E`,
  `U+2066`–`U+2069`, `U+200E`, `U+200F`) e os invisíveis (`U+200B`–`U+200D`, `U+2060`, `U+FEFF`,
  `U+3164`, `U+115F`). Os mesmos do sobre do `perfil`, mais os invisíveis.
- De 1 a 32 caracteres visíveis depois da limpeza, contados em `char`. Hoje o limite é 64; um nome
  maior quebra a lista de membros. O `CHECK` do banco continua em 64, para não invalidar quem já
  tem um nome maior. [palpite no 32]
- No máximo 2 marcas combinantes seguidas, contra o texto "zalgo" que invade as linhas de cima.
  [palpite]
- Não pode começar com `@`, para ninguém se passar por um `@` de outra pessoa (ver abaixo).
- Emoji e acentos são aceitos.
- Sempre texto puro. O `text` do iced não interpreta nada; na web, o Leptos escapa por padrão.

## Onde aparece cada nome

| Lugar | Hoje | Depois |
| --- | --- | --- |
| Autor das mensagens (servidor e conversa privada) | nome exibido | nome exibido; `@` no mini-perfil |
| Lista de membros do servidor | nome exibido | nome exibido; `@` no mini-perfil e quando há homônimos |
| Quem está num canal de voz | nome exibido | nome exibido; `@` no mini-perfil e quando há homônimos |
| Menu de um membro (moderar, adicionar) | nome exibido | nome exibido e `@` no topo do menu |
| Lista de amigos e pedidos de amizade | nome exibido e `@` | igual |
| Enviar pedido de amizade | digita o `@` | igual. O nome exibido nunca serve para achar alguém |
| Cabeçalho da conversa privada | nome exibido e `@` | igual |
| Chamada privada recebida ("Fulano está ligando") | nome exibido e `@` | igual |
| Chamada privada em andamento | nome exibido | igual |
| Avisos ("Agora você e Fulano são amigos", "Dono: Fulano") | nome exibido | igual |
| Nome no LiveKit (`server/src/voice.rs`) | nome exibido, fixado no token | igual. O app mostra o nome do próprio estado, não o do LiveKit |
| Configurações → Conta | nome exibido e `@` | campo editável, `@` e login (só para a pessoa) |
| Mini-perfil (`perfil`) | não existe | nome exibido com estilo, `@` embaixo |

Regra geral: onde a pessoa **decide confiar** em alguém (aceitar amizade, atender chamada, abrir
conversa privada), o `@` aparece sempre ao lado do nome exibido. Onde é só leitura do dia a dia
(mensagens, voz), basta o nome exibido, e o `@` fica a um clique.

## Risco de se passar por outra pessoa

Como o nome exibido não é único, qualquer um pode se chamar "Nilton". O que esta spec faz contra
isso:

1. **O `@` nas decisões de confiança,** como na tabela acima. Pedido de amizade, chamada recebida
   e conversa privada já mostram o `@`; a regra fica escrita para as telas novas seguirem.
2. **Homônimos no mesmo lugar:** se dois membros do mesmo servidor (ou dois na mesma sala de voz)
   têm nomes exibidos iguais depois de normalizar, os dois mostram o `@` ao lado do nome naquele
   lugar. Normalizar = minúsculas, sem acentos e com os caracteres parecidos trocados por um só
   (o "esqueleto" do Unicode UTS #39: `0` e `O`, `l` e `I`, o "а" cirílico e o "a" latino).
   [palpite: o esqueleto completo pede uma tabela grande; dá para começar com minúsculas e sem
   acentos e pôr o esqueleto numa issue à parte]
3. **Sem `@` no começo do nome,** para ninguém escrever "@nilton" como nome exibido.
4. **Sem caracteres invisíveis nem de direção,** para dois nomes que parecem iguais não serem
   diferentes por um caractere que ninguém vê, e para ninguém inverter o texto ao redor.
5. **O `@` não muda à toa:** a troca do `@` (abaixo) tem intervalo mínimo e reserva o antigo.

Fica de fora: apelido por servidor, histórico de nomes e o aviso "Fulano mudou o nome" na
conversa. Se aparecer abuso, o próximo passo é o aviso na conversa privada.

## Trocar o `@` e o login

A triagem do `nome-de-login` deixou a troca do `@` e do login para o `perfil`, e a spec do perfil
ainda não fala dela. Fica aqui, numa issue separada que pode sair depois das outras.
[palpite em tudo desta seção; a decidir na triagem]

- **`@`:** `PATCH /users/@me/username`, com a senha atual. Uma troca a cada 30 dias. O `@` antigo
  vai para `retired_usernames` por 30 dias e depois volta a ficar livre. Isso pede uma coluna de
  data na tabela, sem mexer nos nomes reservados pela migration da v0.23.0, que ficam para sempre.
  Avisa os amigos pelo `USER_UPDATE`.
- **Login:** `PATCH /users/@me/login`, com a senha atual. Sem intervalo, porque ninguém mais vê.
  Continua não podendo ser igual ao `@`. As sessões abertas continuam valendo.
- Na aba Conta, um botão "Trocar" ao lado do `@` e outro ao lado do login, cada um abrindo um
  diálogo com o campo novo e a senha.

## Fora do escopo

- Apelido por servidor (nome diferente em cada servidor).
- Histórico de nomes e aviso de troca de nome.
- Estilo do nome (fonte, cor, sublinhado): é do `perfil`.
- Mudanças na web além do mínimo para não quebrar.

## Plano de testes

**Unidade (`proto`):**

- um nome com espaços repetidos e nas pontas sai limpo;
- caracteres bidi, de controle, invisíveis e quebras de linha são removidos;
- um nome feito só de invisíveis é recusado (vazio depois da limpeza);
- 32 caracteres aceitos e 33 recusados, contados em emoji e acentos;
- mais de 2 marcas combinantes seguidas recusadas;
- um nome começando com `@` recusado;
- a normalização dos homônimos: "Nilton", "nilton" e "Nílton" dão o mesmo resultado.

**Integração do servidor (`server/tests/`):**

- cadastro sem `display_name` grava o `@` como nome exibido;
- cadastro com `display_name` (app antigo) grava o nome enviado, limpo;
- `PATCH /users/@me/profile` com `display_name` troca o nome e devolve o `User` novo;
- o `USER_UPDATE` chega à própria pessoa, aos servidores em comum e aos amigos, e não chega a
  quem não tem nada em comum;
- dois usuários podem ter o mesmo nome exibido;
- nome inválido responde 422, sem login 401, e o limite de frequência 429;
- nenhuma resposta para outra pessoa traz o login.

**Desktop:**

- teste de unidade da regra dos homônimos na lista de membros e na voz;
- o cadastro não mostra mais o campo do nome exibido.

**Funcional (`scripts/teste-nome-exibido.ps1`):**

- cadastrar sem nome exibido e conferir que ele é o `@`;
- trocar o nome exibido e ver a mudança na outra conta, na lista de membros e nas mensagens, sem
  reconectar;
- duas contas com o mesmo nome no mesmo servidor mostram o `@`.

## Issues (a quebrar depois da triagem)

1. `proto` e servidor: as regras do nome exibido, o cadastro sem `display_name` e o
   `display_name` no `PATCH /users/@me/profile` com o `USER_UPDATE`. Divide a rota e o evento com
   a issue 1 do `perfil`.
2. Desktop: o cadastro sem o campo, o campo "Nome exibido" na aba Conta e o nome atualizado ao
   receber o `USER_UPDATE`.
3. Desktop: o `@` nos homônimos e no menu do membro.
4. Servidor e desktop: trocar o `@` e o login.
