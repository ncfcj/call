# Editar e apagar as próprias mensagens

Status: resolved (falta conferir em uso real, no fim deste arquivo)
Prioridade: 52 no backlog
Depende de: nada
Mexe com: `links-no-chat` (o mesmo texto de mensagem no desktop), `governanca` (a restrição
"modificar" passa a ter efeito), `imagens-no-chat` (a imagem vai embora com a mensagem).

Pedido do Nilton em 01/01/2027: especificar e, em seguida, desenvolver.

## Objetivo

- **Apagar:** quem escreveu uma mensagem a apaga. Ela some para todos, com as imagens, e não tem volta.
- **Editar:** quem escreveu muda o texto. Todos veem o texto novo na hora, com a marca "editada".

Vale nos canais, na conversa das salas e nas conversas privadas, no Windows e no Android.

## Regras

| Situação | Editar | Apagar |
| --- | --- | --- |
| Mensagem sua, num lugar em que você escreve | sim | sim |
| Mensagem de outra pessoa (vale também para dono e moderador) | não | não |
| Registro de chamada (perdida ou finalizada) | não | não |
| Canal com a restrição "modificar" para você ou o seu cargo | não | não |
| Canal com a restrição "escrever" apenas | sim | sim |
| Você está de timeout no grupo | não | sim |
| Conversa privada com quem não é mais amigo | não | sim |

- As restrições "escrever" e "modificar" são independentes, como decidido na `governanca`. O dono nunca
  é restringido.
- Editar conta como escrever para alguém: por isso para com o timeout e com o fim da amizade. Apagar só
  tira o que é seu, e continua valendo.
- Não há prazo para editar nem apagar: a mensagem já some sozinha no prazo de todas (`MESSAGE_TTL_DAYS`).
- O texto editado segue os limites do envio (até 4.000 caracteres). Ele só pode ficar vazio se a mensagem
  tiver imagem.
- Editar não muda a data, a ordem nem o prazo da mensagem, não toca som e não a torna não lida.
- Salvar sem mudar nada não marca como editada.
- Apagar remove a linha do banco de vez, e as imagens com ela. Não fica "mensagem apagada" no lugar, nem
  histórico das versões.

## Contrato

- `PATCH /channels/{canal}/messages/{mensagem}` com `{"content": "..."}`: devolve a `Message` com o
  `edited_at` novo. Conta no mesmo limite de mensagens por segundo do envio.
- `DELETE /channels/{canal}/messages/{mensagem}`: 204.
- Erros: 404 para quem não vê o canal, para mensagem que não existe e para mensagem de outro canal; 403
  para mensagem de outra pessoa, registro de chamada e falta de permissão; 422 para texto inválido.
- WebSocket: `MESSAGE_UPDATE` (a `Message` inteira) e `MESSAGE_DELETE` (`channel_id`, `message_id`), para os
  mesmos que recebem o `MESSAGE_CREATE`.

Sem migração: `messages.edited_at` existe desde o esquema inicial, e as imagens já são apagadas junto com a
mensagem (`ON DELETE CASCADE`).

## O que passa com o app fechado ou sem conexão

Hoje o app, ao reconectar, pede só o que veio depois da última mensagem. Isso não conta o que foi editado ou
apagado nesse meio-tempo. Então:

- **Windows:** ao reconectar, cada conversa carregada busca de novo as 100 mensagens mais novas, e elas valem
  no lugar das que estavam na tela.
- **Android:** faz o mesmo com a conversa aberta. As outras buscam só o que é novo, como hoje, e se atualizam
  ao serem abertas: o app reconecta a cada vez que volta à tela, e buscar tudo gastaria os dados móveis. Se a
  última mensagem de uma conversa privada foi apagada, ela se atualiza já, porque aparece na lista.
- Uma mudança numa mensagem mais antiga que essas 100, feita com o app sem conexão, só aparece quando o app
  abrir de novo.
- Uma página pedida antes de um apagamento pode chegar depois dele: a mensagem apagada não volta. A edição
  mais nova sempre vence a mais velha.
- O ponto de não lida some se a mensagem que o acendeu foi apagada, e fica se houver outra não lida.

## Telas

**Windows**

- Com o mouse sobre uma mensagem sua, aparecem no canto direito dela os botões de editar (lápis) e de apagar
  (lixeira), com dica. O botão direito fica livre para os links.
- Editar troca o texto por uma caixa no próprio lugar, já com o foco: Enter salva, Shift+Enter quebra a linha
  e Esc cancela, com os botões "Salvar" e "Cancelar" à vista. Se falhar, o texto digitado continua na caixa.
- Apagar pergunta antes: "Apagar a mensagem?", "Ela some para todos. Não dá para desfazer."

**Android**

- Tocar numa mensagem sua mostra, ao lado de "Copiar" e "Ver perfil", "Editar" e "Apagar".
- Editar usa o campo de mensagem, com "Editando a mensagem" em cima e um X para desistir. O rascunho volta
  depois. Apagar pergunta antes, com o mesmo texto.

**Nos dois**

- "editada", pequeno e atenuado, embaixo do texto.
- Se a mensagem for apagada em outro aparelho durante a edição, a caixa fecha. A imagem dela aberta em tela
  cheia também.

## Versões misturadas

- Publicar o servidor antes dos apps. Com o servidor antigo, o app novo recebe 404 ou 405 e mostra o erro.
- Os apps antigos ignoram os dois eventos: veem a mensagem como era até abrirem o app de novo. Quem baixar uma
  imagem apagada recebe 404, também no app antigo.

## Fora do escopo

- **Dono e moderador apagarem a mensagem de outra pessoa.** Seria a próxima etapa natural; precisa de um
  interruptor de moderação e de decidir se fica registro.
- Ver versões anteriores, desfazer o apagamento, apagar várias de uma vez, apagar "só para mim".
- Tirar ou trocar uma imagem de uma mensagem enviada: apaga-se a mensagem.
- Editar a última com a seta para cima.

## Testes

- **Servidor:** cada linha da tabela de regras; quem não vê o canal recebe 404; mensagem de outro canal; os
  eventos chegam a quem está no grupo ou na conversa, e a mais ninguém; a imagem apagada dá 404; o texto vazio
  com e sem imagem; a ordem e a data não mudam; o limite de edições.
- **`core`:** a página que vale no lugar do que estava na tela, com e sem lacuna; o que chega durante a busca;
  a apagada que não volta; a edição velha que não vence a nova; o ponto de não lida.
- **Android e Windows:** os eventos mudam a conversa; as permissões de cada botão; salvar sem mudar; a falha que
  guarda o texto.

## Conferir à mão

1. No Windows, com duas contas: editar e apagar num canal, numa sala e numa conversa privada, e ver mudar no outro.
2. Apagar uma mensagem com imagem, com a imagem aberta em tela cheia no outro computador.
3. Editar uma mensagem com várias linhas; Enter, Shift+Enter e Esc.
4. Desligar a internet de um, apagar no outro, e religar.
5. O mesmo no celular, com o teclado aberto e com a letra grande.
