# Perfil do usuário: foto, banner, status, sobre, jogos, cartão e estilo do nome

Status: ready-for-human
Prioridade: média (9; importante, não urgente)
Revista em 31/12/2026, quando a primeira etapa foi feita, e de novo no mesmo dia, com o status, o banner, os jogos,
o nome na Steam, a idade da conta e o mini perfil, pedidos pelo Nilton. A versão antiga desta spec, de antes do visual novo, está
no histórico do git.
Vai junto de: `nome-exibido/spec.md` (o nome exibido editável e a troca do `@` e do login), na segunda etapa.

## Etapas

1. **O perfil inteiro, menos o estilo do nome, no servidor e no Windows** (0.35.0). É o que está descrito aqui.
2. **O mesmo no Android, menos o mini perfil**, que depende do mouse (0.5.0 do Android). O que muda lá está em "No Android".
3. **Nome exibido editável e estilo do nome.** O desenho do estilo está no fim desta spec.

## O que a pessoa vê

- **Aba Perfil** nas Configurações: a foto grande, "Escolher foto" (ou "Trocar foto" e "Remover"), o status, o banner
  (com os mesmos botões) e, com um Salvar só, o "Sobre você", os jogos favoritos e o nome na Steam. Uma linha diz quem
  vê isso.
- **Ajustar a foto ou o banner:** um diálogo com o quadro na proporção certa (quadrado, ou 3 por 1). Arrastar posiciona; a roda do mouse ou a barra aproximam, até 6 vezes. O
  que é transparente já aparece com a cor de fundo que os outros vão ver.
- **A foto no lugar das iniciais** em todas as telas: sala, mensagens, membros, conversas e chamada. Sem foto, ou
  enquanto ela não chega, ficam as iniciais.
- **Cartão de perfil:** abre com o clique esquerdo no nome ou na foto de alguém. Mostra o banner (ou uma
  faixa na cor da pessoa), a foto, o nome inteiro, o `@`, o status, o cargo no grupo, o sobre, os jogos, o nome na Steam
  (um clique copia), "No Call desde dezembro de 2026" e o próximo passo: mandar mensagem e ligar, adicionar, aceitar, ou cancelar o pedido. No
  seu, a escolha do status e "Editar perfil". Fecha com um clique fora ou Esc. O clique direito continua abrindo o menu.

- **Mini perfil:** parar o mouse 0,4 s em alguém mostra, ao lado dele, o banner, a foto, o status, o começo do sobre e
  três jogos. Some quando o mouse sai, e não tem botões. Só no Windows.

## Status

| Status | Desenho | O que faz |
| --- | --- | --- |
| Disponível | círculo verde | O padrão |
| Ausente | lua amarela | Só avisa |
| Ocupado | círculo vermelho com um traço | O app não toca o som de mensagem nova; as ligações continuam tocando |
| Invisível | anel cinza, o mesmo de quem está offline | Os outros veem a pessoa offline |

- Aparece no canto da foto (membros, conversas e o seu rodapé) e por extenso no cartão. Fica até a pessoa trocar,
  também depois de fechar o app.
- **O servidor não entrega o Invisível:** para os outros, a pessoa fica offline e o `status` vem como o padrão. Quem está
  numa sala ou manda mensagem continua aparecendo lá: o Invisível esconde a presença, não o que a pessoa faz.
- Não é o "ausente" da chamada, que silencia o microfone e acaba com ela.

## Banner, jogos, Steam e idade da conta

- **Banner:** 768 x 256, com o mesmo caminho e as mesmas proteções da foto.
- **Jogos:** até 6, de até 40 caracteres, digitados com vírgulas. Vazios e repetidos caem.
- **Steam:** até 32 caracteres, só texto. Ninguém confere se a conta é mesmo da pessoa, então não vira link.
- **Idade da conta:** o mês e o ano do cadastro, que já estavam no banco.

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
| `PUT /users/@me/banner`, `DELETE /users/@me/banner` | Troca e tira o banner. Respondem o perfil |
| `GET /banners/{id}` | O JPEG, só para quem vê a pessoa |
| `PUT /users/@me/status` | Muda o status. Responde o `User` |
| `GET /users/{id}/profile` | O `User`, o sobre, os jogos, o nome na Steam, o id do banner e a data da conta |
| `PATCH /users/@me/profile` | Muda o sobre, os jogos e o nome na Steam, de uma vez |
| `USER_UPDATE` | O `User` com a foto ou o status novo, para quem vê a pessoa |

O `User` ganhou `avatar` (o id, ausente sem foto) e `status` (ausente quando é o padrão). Um app antigo ignora o campo e o evento; um servidor antigo não manda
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
9. O banner: escolher, recortar, trocar e remover. Na outra conta, ele aparece ao abrir o cartão.
10. Parar o mouse em alguém nos membros, na sala, nas mensagens e nas conversas mostra o mini perfil; passar rápido não
    mostra, e sair da janela o fecha.
11. Trocar o status muda o desenho na outra conta na hora. Em Invisível, a outra conta vê a pessoa offline, também depois
    de as duas reabrirem o app.
12. Em Ocupado, mensagem nova não toca som, e uma ligação toca.

## No Android

- **Você > Perfil** muda a foto, o banner e os textos; **Você > Status** abre a escolha do status. Sair com texto não
  salvo pergunta antes.
- **O cartão** sobe do pé da tela com um toque na foto de alguém nas mensagens e na chamada, na linha dos membros e dos
  pedidos, no topo da conversa e em "Ver perfil" no menu do amigo e da mensagem. Se alguém liga, ele sai da frente.
- **Escolher a imagem** usa o seletor de fotos do sistema, sem pedir permissão. Arrastar posiciona; dois dedos ou a barra
  aproximam. A conta do recorte é a mesma do Windows (`call_core::crop`).
- **O offline não ganha o anel cinza nas listas**, que já separam quem está online; o anel só aparece no cartão e em
  você, quando está invisível.
- **As últimas 200 imagens ficam no celular**, na pasta privada do app, e somem ao sair da conta.
- O Ocupado não muda nada no celular, que ainda não toca som de mensagem.

Conferir num aparelho de verdade, com duas contas amigas:

1. Escolher uma foto da câmera, tirada em pé e em 200 megapixels: abre em pé, sem fechar o app.
2. Arrastar e aproximar com dois dedos segue os dedos, sem a tela rolar junto.
3. A foto, o banner e o status novos aparecem na outra conta sem reabrir o app.
4. No modo avião, reabrir o app mostra as fotos já vistas.
5. Com o cartão aberto, receber uma ligação mostra a tela de atender.
6. Com o TalkBack, a foto numa mensagem diz de quem é e abre o cartão.

## Fora do escopo

- Status com texto livre ou com prazo, jogo detectado sozinho, ligação com a conta da Steam, pronomes, foto animada e foto
  por grupo.
- Moderação de imagem. Se for preciso, o dono de um grupo não tem hoje como tirar a foto de alguém.

## Estilo do nome (descartado pelo Nilton em 31/12/2026)

- `font`: um de uma lista fixa de fontes embutidas no app (por exemplo: padrão, serifada,
  monoespaçada, arredondada). Nunca o nome de uma fonte qualquer do sistema: o servidor guarda
  só o identificador da lista e recusa o resto. Assim o nome aparece igual para todos.
- `color`: `#rrggbb`. O servidor valida com uma regex exata. Contraste: o app escurece ou clareia
  uma cor que some no fundo (contraste mínimo de 3:1 com o fundo do tema de quem vê). Assim ninguém
  fica com o nome invisível, nem o esconde de propósito.
- `underline`: sim ou não.
- **Guardado como colunas, não como JSON livre:** `name_font`, `name_color`, `name_underline`,
  com `CHECK` no banco.
