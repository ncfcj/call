# Client (os apps)

O app do Windows é o `call-desktop` (iced). O do Android tem o miolo em Rust (`call-mobile`) e as
telas em Kotlin. Os dois usam os mesmos crates:

| Crate | O que tem |
| --- | --- |
| `api-client` | `ApiClient` com todas as rotas REST, o refresh automático e a conexão WebSocket (`ws::connect`) |
| `call-core` | Lógica sem UI e testada à parte: `MessageLog`, `Typing`, `Backoff` e `ConnState` |

O loop do WebSocket fica no `gateway.rs` de cada app. O que segue vale para o app do Windows.

## Sessão

```mermaid
sequenceDiagram
    participant UI as App
    participant AC as ApiClient
    participant API as call-server

    UI->>AC: restore_refresh_cookie() e refresh()
    AC->>API: POST /auth/refresh (cookie)
    alt cookie válido
        API-->>AC: access token + usuário
        UI->>UI: carrega servidores e abre o WebSocket
    else sem sessão
        API-->>AC: 401
        UI->>UI: mostra a tela de entrada
    end
    Note over AC,API: Qualquer chamada que volte 401 faz um refresh e repete uma vez.<br/>Se o refresh também falhar, a UI volta para o login.
```

- **Access token:** fica só na memória do `ApiClient`.
- **Refresh token:** fica num cookie que o próprio `ApiClient` guarda. O app do Windows o salva no
  Cofre de Credenciais, uma entrada por API, e o do Android, cifrado no aparelho.

## WebSocket e reconexão

```mermaid
stateDiagram-v2
    [*] --> Connecting
    Connecting --> Connected: HELLO
    Connecting --> Reconnecting: falhou
    Connected --> Reconnecting: conexão caiu
    Reconnecting --> Connecting: espera 1, 2, 4 ... 30 s
    Connected --> [*]: logout
    Reconnecting --> [*]: logout ou sessão expirada
```

Ao receber o `HELLO` (`on_connected`, em `desktop/src/chat.rs`), o client:

1. manda `SUBSCRIBE` para cada servidor da lista;
2. busca de novo, em cada canal já aberto, as 100 mensagens mais novas, que valem no lugar das que
   estavam na tela: trazem o que chegou, mudou ou foi apagado enquanto a conexão estava caída;
3. recarrega a lista de membros, para incluir quem entrou enquanto a conexão estava caída.

Quando a conexão cai, a presença é zerada, porque não dá para saber quem está online. A espera
entre tentativas dobra até 30 s, com até 25 % a mais de jitter, e volta a 1 s ao conectar.
O heartbeat sai a cada `heartbeat_interval_ms` do `HELLO`.

Cada login tem um `epoch` novo. O loop do WebSocket é uma `Subscription` do iced: no logout, o iced a
derruba, e o socket fecha junto.

## A janela, o ícone e a instância única

- **Ícone ao lado do relógio** (`desktop/src/tray.rs`): criado na abertura, na thread da janela. Os
  cliques e quem abre o Call de novo chegam pela mesma `Subscription`, como `tray::Action`.
- **O X esconde a janela.** Ele fecha o app só com o ajuste desligado (`stay_open`), na tela de
  entrada ou se o ícone não apareceu. "Fechar o Call", no menu, sempre fecha, e é aí que a versão
  nova já baixada se instala.
- **Instância única** (`desktop/src/single.rs`): um evento nomeado do Windows. O segundo processo o
  encontra, o sinaliza e termina; o primeiro mostra a janela. Com o `CALL_API_URL` não há trava, para
  os testes abrirem dois Calls no mesmo computador.
- **O atualizador** não esbarra na trava: o processo antigo termina antes de o instalador abrir o novo,
  e o Windows apaga o evento junto com ele.

## Fotos de perfil

O `desktop/src/photos.rs` guarda as fotos de todas as telas. Todo `User` que chega ensina qual é a foto
atual da pessoa, e o avatar a pede ao ser desenhado: só desce o que apareceu na tela, 6 por vez, e a
memória guarda até 128 pessoas. Enquanto a foto não vem, ou se falhar, ficam as iniciais. O recorte da sua
foto (`call_core::crop`) é feito no app, que manda só os pixels ao servidor
([ADR 0005](../adr/0005-foto-de-perfil-em-pixels.md)).

O resto do perfil só desce quando alguém abre o cartão ou para o mouse na pessoa (`desktop/src/chat/card.rs`).
O que já foi visto fica na memória, com um teto, e o cartão abre com isso enquanto a resposta nova não vem.

## Mensagens

Uma mensagem chega por três caminhos que se sobrepõem: a página inicial do histórico, o
`MESSAGE_CREATE` e a recarga depois de reconectar. O `MessageLog` junta tudo em ordem de id
(UUIDv7), sem duplicar. Entre duas versões da mesma mensagem, fica a editada por último, e a que foi
apagada não volta, nem por uma página pedida antes de ela sumir.

- O envio é por `POST`. A resposta já entra no log, e o eco do WebSocket não duplica.
- "Carregar mensagens antigas" busca `?before=<mais antiga>` e mantém a posição de leitura.
- A lista desce sozinha numa mensagem nova se você já estava no fim. Se você subiu para ler o
  histórico, ela fica onde está.
- **Digitação:** o client manda `TYPING_START` no máximo a cada 7 s enquanto você digita, e
  mostra o aviso dos outros por 8 s, ou até chegar a mensagem da pessoa.
- **Membros:** uma mensagem de um autor que ainda não está na lista recarrega os membros. É o
  caso de quem entrou pelo convite mas nunca abriu o WebSocket.

### Editar e apagar

- Os botões aparecem com o mouse em cima de uma mensagem sua (`desktop/src/chat/edit.rs`). O que você pode
  fazer vem de `call_core::MayChange`, a mesma regra do Android; quem decide é o servidor.
- A caixa de editar toma o lugar do texto e fecha sozinha se a mensagem sumir ou se você não puder mais mudá-la.

### Links

- O que é um link, e qual endereço ele abre, está em `call_core::links`, comum ao Windows e ao Android. Só `http`
  e `https`, sempre pelo endereço que passou pelo parser de URL.
- No desktop, o `text_editor` desenha e seleciona o texto, e o widget `Linked` (`desktop/src/chat/links.rs`) acha o
  link embaixo do mouse. No Android, o miolo manda os links em cada `ChatMessage`, e a tela é o `Links.kt`.
- Se o site de destino não é o que se lê na mensagem, o app mostra o de verdade antes de abrir.

### Imagens

- O `desktop/src/pictures.rs` abre a imagem escolhida, colada ou arrastada, e a reduz até caber nos limites de
  `proto::image`. O que sobe é um JPEG novo, sem os metadados do arquivo.
- As imagens esperam na bandeja, em cima do campo. No envio, elas sobem uma a uma, e a mensagem vai no fim com
  os ids. Se algo falhar, o texto e as imagens voltam para o campo.
- A conversa baixa só as miniaturas do que está carregado, com um teto na memória (`desktop/src/chat/images.rs`).
  A imagem inteira só desce quando alguém a abre.
- Uma mensagem só de imagens leva o texto `[imagem]`, para os apps que ainda não as mostram. O
  `Message::text()` esconde esse texto dos que mostram.
