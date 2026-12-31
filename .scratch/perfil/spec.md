# Perfil do usuário: foto, sobre, cartão e estilo do nome

Status: ready-for-human
Prioridade: média (9; importante, não urgente)
Revista em 31/12/2026, quando a primeira etapa foi feita. A versão antiga desta spec, de antes do visual novo, está
no histórico do git.
Vai junto de: `nome-exibido/spec.md` (o nome exibido editável e a troca do `@` e do login), na segunda etapa.

## Etapas

1. **Foto, sobre e cartão, no servidor e no Windows** (0.35.0). É o que está descrito aqui.
2. **O mesmo no Android.** Até lá, o app Android continua com as iniciais e ignora o evento novo.
3. **Nome exibido editável e estilo do nome.** O desenho do estilo está no fim desta spec.

## O que a pessoa vê

- **Aba Perfil** nas Configurações: a foto grande, "Escolher foto" (ou "Trocar foto" e "Remover") e o "Sobre você",
  com o contador e o Salvar. Uma linha diz quem vê isso.
- **Ajustar a foto:** um diálogo quadrado. Arrastar posiciona; a roda do mouse ou a barra aproximam, até 6 vezes. O
  que é transparente já aparece com a cor de fundo que os outros vão ver.
- **A foto no lugar das iniciais** em todas as telas: sala, mensagens, membros, conversas e chamada. Sem foto, ou
  enquanto ela não chega, ficam as iniciais.
- **Cartão de perfil:** abre com o clique esquerdo no nome ou na foto de alguém. Mostra a foto, o nome inteiro, o `@`,
  o cargo no grupo, o sobre e o próximo passo: mandar mensagem e ligar, adicionar, aceitar, ou cancelar o pedido. No
  seu, "Editar perfil". Fecha com um clique fora ou Esc. O clique direito continua abrindo o menu.

## Sobre

- Até 250 caracteres (`char`) e 6 linhas. O app e o servidor usam a mesma `proto::profile::clean_about`, e o banco tem
  um `CHECK` do tamanho.
- Sempre texto puro. Sem links clicáveis nesta etapa.

## Foto

A decisão e as alternativas estão no [ADR 0005](../../docs/adr/0005-foto-de-perfil-em-pixels.md). Em resumo: o app
abre e recorta, só sobem os pixels (256 x 256, RGB, tamanho exato), e o servidor gera o JPEG.

- **No app de quem escolhe:** PNG, JPG ou WebP de até 32 MB, com limite de lado e de memória, na posição que a câmera
  pediu (EXIF).
- **Na subida (`PUT /users/@me/avatar`):** o corpo tem o tamanho exato, um prazo de 30 s e no máximo 8 envios juntos;
  10 trocas de folga e depois uma a cada 6 minutos.
- **Na descida (`GET /avatars/{id}`):** só para quem vê a pessoa; 404 para os outros. O id muda a cada troca.
- **No app de quem vê:** só abre JPEG de 256 x 256, com limite de memória.

## API

| Rota ou evento | O que faz |
| --- | --- |
| `PUT /users/@me/avatar`, `DELETE /users/@me/avatar` | Troca e tira a foto. Respondem o `User` |
| `GET /avatars/{id}` | O JPEG |
| `GET /users/{id}/profile` | O `User` e o sobre |
| `PATCH /users/@me/profile` | Muda o sobre |
| `USER_UPDATE` | O `User` com a foto nova, para quem vê a pessoa |

O `User` ganhou `avatar` (o id, ausente sem foto). Um app antigo ignora o campo e o evento; um servidor antigo não manda
o campo, e o app mostra as iniciais. **Publicar o servidor antes do app.**

## Conferir no Windows

O que os testes não alcançam, com o app e o servidor desta versão e duas contas que são amigas:

1. Em Configurações > Perfil, "Escolher foto" abre a janela do Windows, só com imagens. Cancelar não muda nada.
2. Uma foto tirada em pé no celular abre em pé.
3. Arrastar segue o mouse, também saindo do quadro; a roda e a barra aproximam. "Usar esta foto" troca na hora.
4. Na outra conta, a foto nova aparece sem reabrir o app: na sala, nas mensagens, nos membros e na chamada.
5. Um `.txt` renomeado para `.png` mostra o erro, e a foto continua a mesma.
6. Com a escala do Windows em 125% e 150%, as fotos pequenas ficam nítidas.
7. O cartão abre inteiro nos quatro cantos da janela.
8. "Remover" volta às iniciais nas duas contas.

## Fora do escopo

- Banner, status personalizado, pronomes, foto animada e foto por grupo.
- Moderação de imagem. Se for preciso, o dono de um grupo não tem hoje como tirar a foto de alguém.

## Estilo do nome (terceira etapa, ainda não feita)

- `font`: um de uma lista fixa de fontes embutidas no app (por exemplo: padrão, serifada,
  monoespaçada, arredondada). Nunca o nome de uma fonte qualquer do sistema: o servidor guarda
  só o identificador da lista e recusa o resto. Assim o nome aparece igual para todos.
- `color`: `#rrggbb`. O servidor valida com uma regex exata. Contraste: o app escurece ou clareia
  uma cor que some no fundo (contraste mínimo de 3:1 com o fundo do tema de quem vê). Assim ninguém
  fica com o nome invisível, nem o esconde de propósito.
- `underline`: sim ou não.
- **Guardado como colunas, não como JSON livre:** `name_font`, `name_color`, `name_underline`,
  com `CHECK` no banco.
