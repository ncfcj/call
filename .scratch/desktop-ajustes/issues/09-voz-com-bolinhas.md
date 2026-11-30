# Quem está na voz com a bolinha de foto, como na web

Status: ready-for-human

## O problema

No app desktop, quem está num canal de voz aparece embaixo dele só como texto: o nome recuado com
espaços, verde e em negrito quando fala, com "(mudo)" ou "(sem som)". A web (`web/src/views/voice.rs`,
`.voice-members` em `web/style.css`) mostra cada pessoa com uma bolinha no lugar da foto.

## O que fazer, igual à web

- Cada pessoa numa linha recuada sob o canal: uma bolinha de 18 px (`--bg-3`, `#383a40`) e o
  nome ao lado.
- Quem fala ganha um anel verde de 2 px em volta da bolinha (`--online`), e o nome continua da
  cor normal.
- Quem está mudo ou sem som fica com o nome em cinza (`--muted`), com a marca ao lado.
- O botão direito numa pessoa continua abrindo o volume dela.

## Fora do escopo

Foto de verdade (o usuário ainda não tem avatar), os emojis 🔇 e 🎧✕ da web (a fonte do iced não
tem emoji; continuam "mudo" e "sem som").

## Como conferir

Numa chamada com alguém: as bolinhas aparecem, o anel verde acende em quem fala, e o nome fica
cinza com "mudo" em quem muta.

## Comments

- `voice_member` em `desktop/src/chat.rs`: a bolinha é um `container` vazio de 18×18 com raio 9,
  fundo `theme::SURFACE_HIGH` (o `--bg-3` da web) e borda de 2 px, verde (`theme::ONLINE`) quando
  a pessoa fala e transparente quando não. O nome fica em `theme::MUTED` quando mudo ou sem som,
  com "mudo" ou "sem som" ao lado. Recuo de 24 à esquerda, como o `padding-left` da web.
- O nome de quem fala não fica mais verde e em negrito: na web só o anel acende.
- Entrou no mesmo PR da issue 08 (#26, v0.1.8), a pedido ("adiciona também").
- Teste: `scripts\teste-desktop-bolinhas.ps1`.
