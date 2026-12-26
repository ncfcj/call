# YouTube na sala: o player oficial, no ponto da fila

Status: ready-for-human
Prioridade: média (46) — escolha do Nilton em 26/12/2026, depois da pesquisa de fontes
Depende de: `spec.md` (a fila, os comandos e o relógio do servidor)

## Objetivo

Colar um link do YouTube no painel **Música** e todos na sala verem e ouvirem o mesmo vídeo, na mesma
fila das músicas do grupo.

Este é o **protótipo**. Ele existe para responder a duas perguntas antes da busca e do acabamento:

1. **O som volta como eco?** O vídeo toca em outro processo (o Edge do Windows), fora da mistura da
   chamada, e o cancelamento de eco do Call só conhece a mistura. Com fone não deve acontecer; com caixa
   de som, o provável é que aconteça.
2. **Os anúncios atrapalham?** Cada pessoa vê os seus, na hora dela. Quem vê um fica para trás e, no fim
   dele, o app pula para o ponto da sala.

## Como funciona

```
link ─ app pede o título ao YouTube (oEmbed) ─ AddVideo ─▶ servidor (fila e relógio) ─ MUSIC_UPDATE ─▶ apps
                                                                      ▲                               │
                                    VideoLength, Pause, Play ─────────┴── janela com o player oficial ◀┘
```

- **O servidor não fala com o YouTube.** Ele guarda o id e o título e conta o tempo. A duração vem do
  primeiro app que abre o vídeo; até lá, vale 12 h. Fica a maior contada, porque durante um anúncio o player
  pode contar a do anúncio.
- **Cada app mostra o player oficial numa janela própria,** que a pessoa move e estica. Ela não pega o foco
  de quem está num jogo.
- **Clicar no vídeo** pausa ou toca para a sala toda. A barra e os outros controles ficam no painel.
- **Mais de 1,5 s fora do ponto da sala:** o player pula para o ponto certo, no máximo a cada 5 s.
- **Fechou a janela:** só a pessoa deixa de ver, e o painel ganha o botão "Abrir o vídeo".
- **O volume** é o da música, só seu. Sem som na chamada, o vídeo fica mudo.
- O app 0.33.0, que não conhece vídeos, continua lendo a fila: `video` é um campo a mais no item.

## Regras do YouTube que a janela cumpre

- O player é o oficial, inteiro e à vista, com 480 x 270 no mínimo, e nada por cima. Por isso ele não fica
  dentro do painel, que abre menus e avisos sobre a tela, e a janela não tem botão de minimizar.
- Não há como tocar só o som, nem baixar ou guardar o vídeo.
- O app se identifica no `Referer` (`https://app.call.desktop/`). Sem isso, o player recusa (erro 153).

## Segurança

- Só um id de 11 caracteres válidos chega à página; o servidor confere, e o app confere de novo.
- A página não sai do endereço dela, não abre janelas (os links do YouTube vão para o navegador), não pede
  permissões e não alcança o resto do app: só manda quatro avisos de texto.
- Os dados do player ficam em `%LOCALAPPDATA%\Call\youtube`, separados do navegador da pessoa.
- O YouTube passa a ver o IP de quem assiste, como em qualquer site com um vídeo dele.

## Como conferir

- Testes automáticos: links, comandos, duração, avisos entre a página e o app.
- `.github/workflows/youtube-windows.yml`: num Windows do GitHub, o player abre e aceita o app. Tocar ele
  não toca ali, nem no Edge comum: o YouTube pede para provar que não é um robô (visto em 26/12/2026).
- **À mão, dois PCs com Windows:** eco com caixa de som; anúncio num dos dois; clicar no vídeo; fechar e abrir
  a janela; compartilhar a tela inteira com som enquanto o vídeo toca.

## Se o protótipo for bem

- Busca dentro do app, pela API de dados (chave grátis; cerca de 100 buscas por dia no total).
- Eco: dar ao cancelamento de eco o som do player, capturado pelo `loopback.rs`.
- Os links dos termos do YouTube e da privacidade do Google no painel, que a API exige.
- Miniaturas e playlists.

## Fontes

- Funcionalidade mínima exigida: https://developers.google.com/youtube/terms/required-minimum-functionality
- API do player: https://developers.google.com/youtube/iframe_api_reference
- Políticas: https://developers.google.com/youtube/terms/developer-policies
