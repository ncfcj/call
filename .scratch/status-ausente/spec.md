# Ausente na chamada ("volto logo")

Status: ready-for-human
Prioridade: média (45; importante, não urgente)

Pedido do Nilton em 25/12/2026: ele sai de perto do computador sem sair do canal de voz, alguém entra
depois, vê que ele está lá e acha que está sendo ignorado. Quem está na sala precisa ver que a
pessoa se ausentou.

## Como os outros resolvem

| Onde | O que faz | O que aproveitamos |
|---|---|---|
| [Webex, "Step away"][webex] | Um botão fecha o microfone e a câmera, o som continua, e a foto vira uma bebida quente com "Stepped away". Voltar devolve o microfone como estava, e ligar o microfone também conta como voltar | Quase tudo: é o modelo daqui |
| [Teams][teams] | "Volto logo" e "Ausente" são status da conta; o segundo também entra sozinho com o PC parado | A marca automática |
| Discord | Não tem na chamada: há [pedidos][discord] de um botão ao lado do mudo, com um símbolo na lista do canal, porque a bolinha de inativo passa despercebida | O lugar do botão e do símbolo |

[webex]: https://kb.wisc.edu/webex/page.php?id=141173
[teams]: https://learn.microsoft.com/microsoftteams/presence-admins
[discord]: https://support.discord.com/hc/es/community/posts/1500000459301-Be-Right-Back-Button-and-clear-state-symbol-in-overlay-and-voice-channel-list

## O que faz

- **Botão da caneca**, ao lado do microfone e do som e na faixa da chamada: fecha o microfone,
  desliga a câmera e avisa os outros. Você continua ouvindo, e a tela que você transmite fica no ar.
- **Voltar:** a caneca de novo, e o microfone volta a como estava; ou ligar o microfone. A câmera não
  liga sozinha. Sair da chamada ou trocar de canal também acaba com a ausência.
- **Quem vê:** todos do servidor, de dentro ou de fora do canal, inclusive quem chega depois. Na lista,
  a caneca e "Ausente" ao lado do nome, com o tempo na dica do mouse; no bloco da chamada, "Ausente há
  5 min". No Android, a caneca e "Ausente" na lista da chamada.
- **Sozinho, para quem esquece:** 10 minutos sem mouse, sem teclado e sem falar marcam a pessoa como
  ausente, contando do último sinal de vida. Só marca, sem fechar o microfone: ela pode estar ali
  ouvindo. Mexer em algo ou falar desfaz. Não vale para quem assiste a uma tela. Desliga em
  Configurações > Notificações.

## Escolhas do agente, fáceis de trocar

- Os 10 minutos, os textos, a caneca e o amarelo.
- A marca automática ligada de fábrica.
- A câmera desligar e não voltar sozinha.

## Limites

- Precisa do servidor novo. Com ele, um app antigo mostra o ausente do botão como mudo.
- Só nos canais de voz de servidor: na chamada privada, o servidor não repassa o estado de ninguém.
- Quem joga só com o controle de videogame, sem falar, é marcado depois de 10 minutos: o Windows não
  conta o controle.
- O Android mostra a ausência dos outros, mas ainda não tem o botão.

## Como conferir

Com o servidor novo e duas contas, em dois PCs:

1. A entra num canal de voz e clica na caneca: o microfone fica vermelho e a coluna diz "Ausente, com
   o microfone fechado".
2. B, fora do canal, vê a caneca e "Ausente" ao lado de A. B entra e vê o mesmo no bloco; depois de um
   minuto, com o tempo.
3. A fala: B não ouve. B fala: A ouve.
4. A clica no microfone: some a ausência, e B volta a ouvir.
5. A fica 10 minutos sem tocar em nada nem falar: B vê "Ausente há 10 min". A mexe o mouse: some.
