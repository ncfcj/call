# Jogo remoto com controle (estilo Parsec e Steam Remote Play)

Status: needs-triage
Prioridade: baixa (26; nem urgente nem importante) — depende do acesso à tela; o maior de todos
Depende de: `acesso-a-tela-compartilhada` (permissão, canal de comandos e mouse e teclado) e,
por ela, `compartilhamento-de-tela`

## Objetivo

O convidado usa o próprio controle (gamepad), mouse e teclado, e o app manda os comandos ao host,
que os aplica como se fossem locais. A ideia é jogar junto um jogo que roda só na máquina do host.

## Escopo inicial

- Um ou mais convidados liberados, cada um com um controle virtual próprio no host.
- Perfil de compartilhamento de baixa latência: taxa de quadros alta e o som do jogo junto.
- Indicador de latência para o convidado.

## Pontos de atenção

- **Latência é o produto.** Parsec e Steam Remote Play usam conexão direta entre as máquinas,
  codificador por hardware e protocolo próprio, com poucas dezenas de ms. O WebRTC pelo SFU do
  LiveKit tem buffers de jitter e um salto a mais. Medir cedo (um protótipo) antes de investir:
  pode dar para jogos casuais e cooperativos e não dar para jogos competitivos.
- **Codificação por hardware** é obrigatória para 60 fps sem pesar na CPU do host que está
  jogando. Mesma verificação da `chamada-de-video`.
- **Controle virtual no host.** O Windows não tem uma API simples e livre para criar um gamepad
  virtual. Opções: o driver ViGEmBus (o projeto foi encerrado pelo autor e exige instalar um driver
  com administrador), ou a API `InputInjector` do Windows, que injeta gamepad mas exige app
  empacotado com uma capacidade restrita. As duas mudam o instalador atual (NSIS, sem
  administrador).
- **Ler o controle no convidado.** Um crate como o `gilrs`. Mandar o estado do controle pelo canal
  de dados sem garantia de entrega, várias vezes por segundo.
- **Som do jogo.** O mesmo loopback excluindo o próprio app do compartilhamento de tela.
- **Custo.** Vídeo a 60 fps em resolução alta é o cenário mais caro no LiveKit Cloud.
- **Segurança.** As regras do `acesso-a-tela-compartilhada` valem igual. O controle virtual some ao
  revogar.

## Possíveis impossibilidades

- **Jogos com antitrapaça** (o que vale para muitos jogos online) costumam bloquear ou punir
  controle e entrada sintéticos. Não dá para contornar, nem deveríamos.
- **Latência de jogo competitivo** pelo SFU pode não ser alcançável. Se o protótipo mostrar isso, a
  saída seria uma conexão direta entre as duas máquinas (WebRTC P2P fora do LiveKit), uma mudança
  grande de arquitetura a decidir num ADR.
- **Gamepad virtual sem administrador**: provavelmente impossível no instalador atual.

## Muda o que já existe

Talvez o instalador (driver do controle virtual com administrador). Isso precisa de decisão
explícita antes de começar.

## Plano de testes

Primeiro, um protótipo que mede a latência de ponta a ponta (do botão no convidado ao quadro
voltando) em rede local e entre cidades; o resultado decide se a funcionalidade segue.

Automatizados:

- Codificação e decodificação do estado do controle (botões, eixos, gatilhos) com casos fixos e
  um teste de propriedade (ida e volta sem perda).
- Mapeamento de vários convidados para controles virtuais distintos e remoção ao revogar.

Funcional (`scripts/teste-jogo-remoto.ps1`): liberar um convidado com controle; o host vê um
controle novo no painel de controles do Windows; o convidado joga um jogo simples; revogar e o
controle some; dois convidados com controles separados; medir a latência exibida e comparar com a
meta definida no protótipo.

Medição: CPU, GPU e memória do host jogando e compartilhando, comparados com o jogo sem o app.

Regressão: a comum, mais os testes do compartilhamento de tela e do acesso à tela: mouse e teclado
remotos continuam iguais, e sem liberação nenhum controle virtual é criado.
