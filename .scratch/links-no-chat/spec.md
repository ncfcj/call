# Links no chat

Status: feito no app do Windows (0.37.0) e no Android (0.6.0); endereço sem `https://` desde a 0.37.1 e a 0.6.1

Depende de: nada
Bloqueia: nada

## Objetivo

Um link numa mensagem aparece destacado, e um clique (ou toque) o abre no navegador padrão. Vale nos canais
de texto, na conversa das salas e nas conversas privadas, no Windows e no Android.

## O que é um link

A regra é uma só para os dois apps: `crates/core/src/links.rs`.

- `http://` e `https://`, em maiúsculas ou minúsculas, e `www.` sem o protocolo, que abre como `https://`.
- Um site sem protocolo nem `www.`, como `google.com`, que também abre como `https://` (pedido do Nilton em
  02/01/2027). Ele é reconhecido pela terminação:
  - as mais usadas bastam (`.com`, `.br`, `.tv`, `.gg`, `.io`), e também `.com.ar`, `.co.za` e parecidas;
  - as que também são palavra ou arquivo (`.me`, `.to`, `.de`, `.rs`, `.link`) só contam com um caminho depois,
    como `wa.me/55`. Sem isso, "ok.de boa" e "main.rs" virariam link;
  - e-mail, nome de arquivo, número de versão e endereço IP sem `http://` são texto comum.
- O link vai até o primeiro espaço, aspas ou `<` `>`. A pontuação do fim da frase fica de fora. Um `)` só
  entra se abriu dentro do link, como nos da Wikipédia.
- Qualquer outro protocolo (`javascript:`, `file:`, `ftp:`, `mailto:`) é texto comum.

## No Windows

- O link fica sublinhado, na cor de destaque, e o cursor vira a mãozinha.
- O clique abre. Arrastar por cima continua selecionando, e o Ctrl+C continua copiando o trecho.
- O botão direito num link mostra "Abrir link" e "Copiar link".
- Um link comprido, sem espaço, quebra a linha em vez de sair da coluna.

## No Android

- O toque no link abre. O toque em outro lugar da mensagem, ou demorado no link, mostra as ações dela.
- Nas ações, "Copiar link" aparece quando a mensagem tem um link só e mais algum texto.
- O leitor de tela lê a mensagem inteira, e cada link é uma ação dela.

## Segurança

O texto vem de outras pessoas.

- O app só abre o endereço que passou pelo parser de URL, nunca o trecho da mensagem.
- No Windows, a abertura é pelo `ShellExecuteExW` (crate `open`, com `shellexecute-on-windows`), sem `cmd`.
- `https://banco.com@outro.com` abre o `outro.com`: nunca vira link.
- Caracteres invisíveis e os que invertem a ordem do texto encerram o link.
- **Site disfarçado:** se o site de destino não é o que se lê (uma letra de outro alfabeto, um IP escrito como
  número), o clique não abre direto. No Windows, abre o menu do link com o site de verdade no alto; no Android,
  uma pergunta. Um endereço com acento, como `https://ação.com.br`, passa pelo mesmo aviso. Isso substitui a
  dica ao passar o mouse da primeira versão desta spec: o aviso só aparece quando há o que avisar.

## Como foi feito no Windows

O `rich_text` do iced tem trechos clicáveis, mas não deixa selecionar. Por isso o texto continua num
`text_editor`, que pinta os links, e um widget em volta (`desktop/src/chat/links.rs`) acha o link embaixo do
mouse num parágrafo igual, que nunca é desenhado. Um teste confere que os dois quebram as linhas do mesmo jeito.

## Fora do escopo

- Prévia do link (título, imagem): pede buscar a página no servidor, e uma spec própria.
- Markdown (`[texto](url)`), e links em outros lugares, como o "Sobre" do perfil.

O servidor e o protocolo não mudam, e a ordem de publicação não importa.

## Conferir

No Windows, `scripts/teste-links-no-chat.ps1`. Num celular:

1. Tocar num link abre o navegador, ou o app do site, e voltar cai na conversa.
2. Tocar fora do link, e segurar o dedo nele, mostra as ações da mensagem.
3. "Copiar link" copia só o endereço.
4. Com o TalkBack, as ações da mensagem incluem "Abrir" e o endereço.
