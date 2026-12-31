# O toque que quem liga escolhe

Status: wontfix (descartada pelo Nilton em 31/12/2026)
Prioridade: baixa (31; nem urgente nem importante) — pede upload de áudio e moderação para um ganho pequeno
Depende de: 02 (a chamada no desktop e o toque personalizado de quem recebe).

## Ideia

Hoje (0.16.0) cada pessoa escolhe o toque que ela mesma ouve quando recebe uma chamada. A ideia é
estender para o som que toca para quem liga enquanto espera: quem recebe escolhe o que os amigos
ouvem ao ligar para ela (o "toque de espera").

## Pontos de atenção

- O áudio precisa ir para o servidor (upload, limite de tamanho e de duração, formato) e chegar ao
  app de quem liga. Hoje o toque fica só no computador de quem o escolheu.
- Moderação: é um áudio que outra pessoa é obrigada a ouvir. Um botão de silenciar do lado de quem
  liga, e talvez só entre amigos.
- O limite de duração do toque (`MAX_SECS`, hoje 60 s) pode mudar para caber aqui.
