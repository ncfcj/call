# Links no chat

Status: needs-triage
Prioridade: média (34; importante, não urgente) — pequena e esperada em qualquer chat
Depende de: nada
Bloqueia: nada

## Objetivo

No app desktop, um link numa mensagem (de canal ou privada) aparece destacado. Clicar nele abre o
endereço no navegador padrão do computador.

## Escopo inicial

- Reconhecer `http://` e `https://` no texto da mensagem, e também `www.` sem o protocolo (abre
  como `https://`).
- O link aparece sublinhado, com a cor de destaque, e o cursor vira a mãozinha em cima dele.
- Clicar abre no navegador padrão. O app continua aberto, e a mensagem não muda.
- Clicar com o botão direito no link mostra "Abrir link" e "Copiar link".
- Vale para as mensagens de canal de texto, do chat do canal de voz e das conversas privadas.

## Fora do escopo

- Prévia do link (título, imagem, cartão do site): fica para uma spec própria, que pede buscar a
  página no servidor.
- Markdown (`[texto](url)`): só o endereço escrito como está.
- Abrir outros protocolos (`file:`, `mailto:`, `javascript:` e semelhantes).
- A web, que está congelada.

## Pontos de atenção

- **Segurança.** O texto vem de outras pessoas. Só abrir `http` e `https`, depois de validar o
  endereço com um parser de URL. Nunca passar o texto a um shell. No Windows, abrir pelo
  `ShellExecuteW` com o endereço já validado (o crate `open` ou o `webbrowser` fazem isso;
  conferir antes se cabe um dos dois sem dependência nova pesada).
- **Endereço enganoso.** Uma URL com caracteres parecidos (IDN, punycode) pode imitar outro site.
  Para começar, mostrar o endereço completo numa dica ao passar o mouse. Um aviso "Você está
  saindo do Call" fica como opção de triagem.
- **Onde o link termina.** Pontuação no fim (`.`, `,`, `)`, `!`, `?`) não entra no link, a não ser
  que um `(` esteja aberto dentro dele (links da Wikipedia).
- **Renderização.** O iced 0.14 tem `rich_text` com trechos clicáveis (`span(..).link(..)`).
  Conferir se ele mantém a seleção e a cópia de texto que a mensagem já tem (ajuste 02 do
  `desktop-ajustes`). Se não mantiver, decidir qual dos dois vale mais.
- **Mensagem comprida.** Um link enorme sem espaço precisa quebrar a linha, sem esticar a coluna.

## Possíveis impossibilidades

Nenhuma conhecida.

## Muda o que já existe

Só o desenho do texto da mensagem no desktop. O servidor e o protocolo não mudam: o link continua
sendo texto da mensagem.

## Plano de testes

Automatizados:

- Achar os links num texto: começo, meio e fim; vários na mesma mensagem; `www.` sem protocolo;
  pontuação no fim; parênteses; nada achado em `javascript:alert(1)`, `file:///C:/` e
  `ftp://`.
- A validação recusa o que não é `http` ou `https`.

Funcional (`scripts/teste-links-no-chat.ps1`):

- Mandar uma mensagem com um link e ver o destaque nas duas janelas.
- Clicar e ver o navegador padrão abrir.
- Usar "Copiar link" e colar.
- Ver que `javascript:` e `file:` aparecem como texto comum.
- Ver que copiar o texto da mensagem ainda funciona.
- Testar no chat do canal de voz e numa conversa privada.

Regressão: a comum do chat.
