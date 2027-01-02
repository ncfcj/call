# Desenvolvimento do Call

MVP de chat de texto e voz estilo Discord, num monorepo Rust (um workspace Cargo).
O servidor é o *control plane* (auth, servidores, canais, chat via WebSocket e tokens de voz);
a voz, a tela e a câmera vão direto do app desktop para o Nexus, o nosso SFU (repositório
`ncfcj/nexus`; veja `docs/architecture/09-voz.md`).

## Estrutura

| Caminho | Conteúdo | Alvo |
| --- | --- | --- |
| `crates/proto` | Contrato REST e eventos WS, compartilhado entre servidor e apps | Todos |
| `crates/api-client` | Chamadas REST (`reqwest`) e o WebSocket, para os apps | Windows e Android |
| `crates/core` | Estado do client sem dependência de UI | Todos |
| `crates/mobile` | O miolo do app Android: sessão, conexão e estado, entregues ao Kotlin pelo UniFFI | Android (e nativo, nos testes) |
| `server/` | Binário `call-server` (axum + tokio + sqlx) | Nativo |
| `desktop/` | App desktop nativo (iced), o client principal | Windows |
| `android/` | App Android (Kotlin e Compose): só as telas e o que é do sistema | Android 10 ou mais novo |
| `migrations/` | Migrations SQL, aplicadas automaticamente na subida do servidor | |
| `docker-compose.yml` | Postgres 17 | |

O projeto é desktop first: o `desktop/` é o client principal (Fase 4). A versão web saiu
do projeto em 25/12/2026.

## Rodando localmente

Pré-requisitos: Rust estável e Docker Desktop.

Servidor:

```powershell
copy .env.example .env
docker compose up -d
cargo run -p call-server
```

Teste: `curl http://127.0.0.1:3000/health` deve responder `{"status":"ok",...,"database":true}`.

App desktop, em outro terminal (sem `CALL_API_URL`, ele usa a API de produção):

```powershell
$env:CALL_API_URL="http://127.0.0.1:3000"; cargo run -p call-desktop
```

A sessão fica no Cofre de Credenciais do Windows (uma entrada por API), então o app abre já
logado. O botão Sair apaga a entrada.

Testes do app: `scripts\teste-desktop.ps1` (login e sessão), `scripts\teste-desktop-chat.ps1`
(servidores e chat, com o robô do `teste-client.ps1` conversando com você) e
`scripts\teste-desktop-voz.ps1` (chamada de voz com o app do celular, em outra rede) e
`scripts\teste-desktop-ptt.ps1` (Push-to-Talk: no diálogo Áudio, uma tecla global que abre o
microfone só enquanto está apertada) , `scripts\teste-desktop-tab.ps1` (Tab e Shift+Tab trocam de
campo no login e no cadastro, e Enter entra) , `scripts\teste-desktop-copiar.ps1` (selecionar e
copiar o texto das mensagens) , `scripts\teste-links-no-chat.ps1` (abrir e copiar os links das
mensagens) , `scripts\teste-desktop-volume.ps1` (volume de cada pessoa na
chamada, de 0% a 200%) , `scripts\teste-desktop-configuracoes.ps1` (engrenagem de Configurações,
no fim da coluna dos servidores, com as seções Áudio e Sobre), `scripts\teste-desktop-log.ps1`
(log em `%APPDATA%\Call\log.txt` e aviso quando o áudio não sai),
`scripts\teste-desktop-dispositivo.ps1` (a aba Áudio lista todos os dispositivos do Windows, e o microfone e a saída salvos funcionam ao entrar na voz),
`scripts\teste-desktop-chiado.ps1` (sem chiado ao desmutar ou apertar o Push-to-Talk),
`scripts\teste-desktop-atualizacao.ps1` (a tela de atualização na abertura, com as novidades),
`scripts\teste-desktop-janela.ps1` (tamanho mínimo da janela, com tudo visível),
`scripts\teste-compartilhamento-de-tela.ps1` (compartilhar a tela ou uma janela e assistir à dos
outros, com duas janelas do app),
`scripts\teste-desktop-cpu-tela.ps1` (a CPU e a memória de quem assiste a uma tela 4K 60fps, no bloco e na tela cheia),
`cargo run --release -p call-desktop --example medir_tela -- 120 --janela` (com um Nexus local e o `NEXUS_SEGREDO` dele: transmite a Tela 1 e assiste a ela no mesmo processo, pelo código do app, e mostra a cada 2 s a memória e os quadros que chegam, com o resumo no fim; a medição de 1 h está no `deploy/wsl/LEIA.md`, seção 7.6),
`scripts\teste-desktop-bolinhas.ps1` (quem está na voz com a bolinha de foto),
`scripts\teste-desktop-novidades.ps1` (as novidades da versão na primeira abertura depois de atualizar),
`scripts\teste-cargos.ps1` (o dono nomeia e destitui moderadores e liga os interruptores de moderação),
`scripts\teste-expulsar.ps1` (expulsar do servidor, pelo dono ou por um moderador liberado),
`scripts\teste-desktop-expulsar.ps1` (no app, quem é expulso vê o aviso e perde o servidor e a chamada),
`scripts\teste-origem.ps1` (a API só atende os apps, que não mandam `Origin`),
`scripts\teste-timeout.ps1` (timeout com prazo e remover da chamada, pelo dono ou por um moderador liberado),
`scripts\teste-restricoes.ps1` (restringir quem escreve num canal, por cargo ou por pessoa),
`scripts\teste-desktop-moderacao.ps1` (no app, o menu do botão direito, o selo de cargo, a aba Moderação e o próprio timeout),
`scripts\teste-desktop-restricoes.ps1` (no app, o diálogo de restrições do canal e a caixa desligada para quem não pode escrever),
`scripts\teste-desktop-servidor.ps1` (no app, o menu do ícone do servidor, a aba Servidor, os diálogos de transferência e de moderação, sair, excluir e a lista de membros ao vivo),
`scripts\teste-desktop-convites.ps1` (no app, o botão Convite e os convites de uso único ou com prazo, gerados só pelo dono e pelos moderadores),
`scripts\teste-desktop-convites-ativos.ps1` (no app, o aviso do convite gerado, com o código, por 30 segundos),
`scripts\teste-desktop-sons-de-entrada.ps1` (no app, os sons de entrada e saída: o padrão e o escolhido por cada pessoa),
`scripts\teste-desktop-som-de-mensagem.ps1` (no app, o som de mensagem nova: quando toca, quando não toca e os interruptores da aba Notificações),
`scripts\medir-ruido.ps1` (fora do app, mede o RNNoise e o DeepFilterNet com gravações fixas: CPU, atraso e qualidade, e grava as saídas para ouvir),
`scripts\teste-codigo-fixo.ps1` (o código fixo foi aposentado: só um convite gerado dá entrada),
`scripts\teste-limite-websocket.ps1` (uma rajada de eventos no WebSocket recebe rate_limited, e o heartbeat continua),
`scripts\teste-desktop-limiar.ps1` (o modo de entrada na aba Áudio: sempre aberto, detecção de voz com a barra e o medidor, e o "Testar microfone"),
`scripts\teste-desktop-ruido.ps1` (o cancelamento de ruído na aba Áudio: Desligado, Padrão e Avançado, trocados no meio da chamada),
`scripts\teste-desktop-saida.ps1` (a chamada toca com a saída do Windows em 192 kHz, e a escolha de dispositivo, o eco, o mudo e o limiar continuam iguais),
`scripts\teste-desktop-som-dos-outros-apps.ps1` (na chamada, o Windows não abaixa o som do jogo e da música, mesmo com "Atividade de comunicação" em reduzir 80%),
`scripts\teste-tela-fonte.ps1` (a transmissão nunca passa da resolução da tela ou janela, e os nomes do diálogo de compartilhar cortam com "..."),
`scripts\conferir-wsl-pc.ps1` (no PC servidor: o WSL e o Docker como manda o `deploy\wsl\LEIA.md`, subindo sem login),
`scripts\conferir-call-pc.ps1` (no PC servidor, depois de reiniciar sem login: o WSL, os contêineres, o /health, o Call de pé antes do login, as portas 3000 e 5432 fechadas na rede de casa, os segredos e o timer do backup),
`scripts/teste-instalar.sh` (no Ubuntu: o instalar.sh pergunta só o domínio, cria os segredos e não muda nada ao rodar de novo),
`scripts/teste-compose-producao.sh` (no Ubuntu do PC servidor: o compose de produção numa cópia de teste, com o banco fechado, o papel sem superusuário, o restart e a volta do atualizar.sh para a versão anterior),
`scripts/teste-backup.sh` (no Ubuntu do PC servidor: o backup do banco numa cópia de teste, com a restauração e as contagens, a retenção de 7 diários e 4 semanais, a falha com o banco parado, o ping do monitor e o timer do systemd),
`scripts/teste-migracao.sh` (no Ubuntu do PC servidor: o migrar-banco.sh com um Postgres no papel do Neon, a ida, a recusa de um banco com tabelas, o --substituir, o --so-comparar, a volta e a senha fora da saída),
`scripts/teste-tunel.sh` (no Ubuntu do PC servidor: o cloudflared do compose ligado pelo tunnel.env, com o token só para ele),
`scripts/teste-deploy-github.sh` (no Ubuntu: o deploy-github.sh com um GitHub de mentira, o deployment novo publicado uma vez só, a falha sem repetir e o lock),
`scripts\teste-desktop-amigos.ps1` (no app, a tela de Amigos: pedir pelo nome e pelo menu de um membro, aceitar, recusar, cancelar, desfazer e a presença dos amigos),
`scripts\teste-desktop-mensagens-privadas.ps1` (no app, conversar com um amigo: mandar, receber, o "digitando", a ordem pela última mensagem, as não lidas com o ponto no ícone da barra de tarefas e a caixa desligada depois de desfeita a amizade),
`scripts\teste-desktop-atualizacao-silenciosa.ps1` (a atualização sem a janela do instalador: na abertura, pelo botão, ao fechar e o aviso de falha),
`scripts\teste-desktop-bandeja.ps1` (o ícone ao lado do relógio, o X que esconde a janela e abrir o Call duas vezes),
`scripts\teste-desktop-resolucao.ps1` (o clique no lugar certo depois de trocar a resolução, a escala, o monitor e o tamanho da janela) e
`scripts\teste-desktop-chamada-privada.ps1` (no app, a chamada com um amigo: o diálogo e o toque, recusar, deixar desistir com a barra piscando, a janela por cima dos outros apps, a chamada perdida na conversa, atender, a página da chamada e os controles em ícones, ligar e cancelar, uma voz por vez, ligar para quem está offline, Ligar e Enviar mensagem no menu de uma pessoa, o toque personalizado, sair do servidor pelo menu, com o dono passando o servidor antes, e as teclas de atender e recusar).
`scripts\teste-desktop-chamada-ajustes.ps1` (só os ajustes da chamada que ainda não foram aprovados: os blocos da chamada iguais e dentro da faixa com a janela estreita; aponta para a API na nuvem e pede um amigo de verdade na chamada).
`scripts\teste-desktop-esc.ps1` (o Esc fecha os diálogos, um por vez, os menus e a tela cheia; as restrições do canal e o adicionar servidor como modais).

Instalador do Windows (NSIS, por usuário, sem pedir administrador), com o
[cargo-packager](https://github.com/crabnebula-dev/cargo-packager):

```powershell
cargo install cargo-packager --locked
cargo packager --release -p call-desktop   # gera o ...-setup.exe no target, em release\
```

Teste: `scripts\teste-instalador.ps1`; com `-Sandbox`, instala num Windows Sandbox, uma máquina
limpa e sem GPU (precisa do recurso `Containers-DisposableClientVM`).

Para lançar uma versão, pelo navegador ou pelo celular, com tudo já na `main`:

1. Se a versão depende de algo novo no servidor, publique-o antes: Actions >
   [Deploy do servidor](https://github.com/ncfcj/call/actions/workflows/deploy-servidor.yml) > Run workflow.
2. Actions > [Release Windows](https://github.com/ncfcj/call/actions/workflows/release.yml) >
   Run workflow, na `main`. Leva cerca de 20 minutos.
3. Confira se a [versão mais nova](https://github.com/ncfcj/call/releases/latest) é a que você lançou.

**Não crie tag nem release à mão.** O workflow (`release.yml`) usa a versão do `Cargo.toml` e o
último commit da `main`, e cria a tag `vX.Y.Z` só no fim. Ele para se a tag já existir e espera o
`ci-ok` do commit (`scripts/confere-commit.sh`; teste em `scripts/teste-confere-commit.sh`).

As novidades da release saem da seção da versão no `CHANGELOG.md` (até 5 itens curtos): cada PR que sobe a versão acrescenta a sua linha, e o CI e
a release falham sem ela (`scripts\notas-da-versao.ps1`; teste em
`scripts\teste-notas-da-versao.ps1`). O app instalado confere a release mais nova ao
abrir e a cada 6 h. Na abertura, fora de uma chamada, atualiza sozinho numa tela com as
novidades; depois, mostra um aviso
com o botão de atualizar. O botão de Configurações > Sobre procura na hora, baixa, instala e
reinicia (nunca durante uma chamada). Atualizar baixa o instalador, confere a assinatura com a chave pública
de `desktop/src/update.rs` e o roda.

## App Android

As regras ficam no `crates/mobile`, em Rust. O Kotlin (`android/app`) lê retratos prontos (`Home`,
`GuildPage`, `Chat`) sempre que o miolo avisa que algo mudou, e manda ações. O que é do Android
fica nele: guardar a sessão cifrada, avisar que o app foi para trás e que a rede mudou. A spec, com
as próximas etapas, está em `.scratch/app-android/spec.md`.

Precisa do Android SDK (`platforms;android-36` e `ndk;29.0.14206865`), do Java 21, do cargo-ndk
(`cargo install cargo-ndk@4.1.2 --locked`) e do alvo (`rustup target add aarch64-linux-android`).
No Linux ou no WSL, com `ANDROID_HOME` e `ANDROID_NDK_HOME` apontando para eles:

```bash
./android/miolo.sh        # compila o miolo e gera o Kotlin dele; repita quando o miolo mudar
cd android
./gradlew testDebugUnitTest                       # os testes das telas, sem celular nem emulador
./gradlew lintRelease assembleRelease             # app/build/outputs/apk/release/app-release.apk
./gradlew assembleDebug -PcallUrl=http://10.0.2.2:3000   # emulador, com o servidor deste PC
```

No emulador, monte o miolo também para ele: `ABIS="arm64-v8a x86_64" ./android/miolo.sh`. Só para
os testes, `ABIS="" ./android/miolo.sh` pula a parte do NDK.

Todo PR que mexe no app ou nos crates monta um APK de teste (`.github/workflows/android.yml`), que
sai como artefato do run. Ele aponta para o servidor de produção, usa uma chave de teste e não se
atualiza. Instala como "Call teste", ao lado do app da release.

A release do Android é separada da do Windows. A versão é o `callVersao` de
`android/gradle.properties`, e as novidades ficam em `android/CHANGELOG.md`. Para publicar, com as
duas na main: Actions > **Release Android** > Run workflow (`release-android.yml`). Ela cria a
release `android-vX.Y.Z` e atualiza a `android`, que tem sempre a mais nova:

- `https://github.com/ncfcj/call/releases/download/android/call-android.apk`: para instalar;
- `https://github.com/ncfcj/call/releases/download/android/android.json`: o que o app lê ao abrir e
  a cada 6 h. Com versão nova, ele mostra as novidades, baixa o APK e o entrega ao Android.

A chave de assinatura nasce uma vez só, com `scripts\chave-android.ps1`, que também a grava nos
segredos `ANDROID_CHAVE` e `ANDROID_CHAVE_SENHA`. Sem ela ninguém atualiza: guarde uma cópia.
Para testar a atualização num build local, `-PupdateUrl=https://…/android.json` (o Android recusa
`http`).

## Perfis de build

O servidor e o app desktop usam o `release` padrão, otimizado para velocidade.

## Qualidade

O CI barra o PR se algum destes portões falhar: formatação, análise estática (clippy com as
regras do workspace), 100% dos testes passando, dependências
(vulnerabilidades e licenças) e testes de mutação. Detalhes, e como rodar cada um localmente, em
[docs/qualidade.md](docs/qualidade.md).

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

Os testes de integração do servidor (`server/tests/`) precisam do Postgres do `docker compose`
ligado e de `DATABASE_URL` no ambiente: cada teste cria e apaga um banco próprio.

### Teste funcional de cada etapa

Cada etapa tem um script em `scripts/` que passa pelo fluxo real contra o servidor rodando
(`cargo run -p call-server`) e imprime OK ou FALHOU por passo:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\teste-servidores.ps1
```

| Script | Etapa |
| --- | --- |
| `teste-servidores.ps1` | Servidores, canais, convite, permissões de dono e histórico de mensagens |
| `teste-websocket.ps1` | Ticket, heartbeat, inscrição, presença, digitação e mensagem em tempo real com três conexões |
| `teste-client.ps1 -Convite <código>` | Um robô entra no seu servidor e conversa com você no app (veja abaixo) |
| `teste-chamada-servidor.ps1` | Chamada privada no servidor, com robôs: tocar ao conectar, atender e o token da sala no Nexus, recusar, cancelar, ligações cruzadas, ocupado, perdida (30 s) e a amizade desfeita |
| `teste-rate-limit.ps1` | Limite de tentativas (429), tamanho do corpo (413) e formato dos erros |
| `teste-nome-de-login.ps1` | Login separado do nome público: entra pelo login, pede amizade pelo nome público e o login não aparece para os outros |
| (manual) | Retenção de mensagens (veja abaixo) |
| (manual) | Chamada de voz entre duas janelas (veja abaixo) |

Os dados criados ficam no banco local, e o script mostra no fim o login de um usuário de teste.
O login de um robô é o nome público com `.l` no fim (`Get-LoginName` no `scripts/comum.ps1`).

**Retenção de mensagens:** este comando põe uma mensagem de 40 dias atrás em cada canal de texto.
Reabra o app para vê-la; depois reinicie o servidor (ele expurga na subida) e reabra o app de
novo: ela some, e o começo do histórico avisa do prazo.

```powershell
docker compose exec postgres psql -U call -d call -c "INSERT INTO messages (id, channel_id, content) SELECT (lpad(to_hex((extract(epoch from now() - interval '40 days') * 1000)::bigint), 12, '0') || '7000' || '8' || substr(md5(id::text), 1, 15))::uuid, id, 'mensagem vencida' FROM channels WHERE kind = 'text'"
```

**Chat com o robô.** Com o servidor e o app desktop rodando (`CALL_API_URL` acima):

1. Crie uma conta, crie um servidor e gere um convite pelo botão Convite.
2. Rode `powershell -ExecutionPolicy Bypass -File scripts\teste-client.ps1 -Convite <código>`.
   O robô aparece online, digita e manda uma mensagem. Ele responde cada mensagem sua.
3. Pare o servidor (Ctrl+C), espere alguns segundos e suba de novo. O app volta a se
   conectar sozinho, e nenhuma mensagem some.
4. Feche e abra o app: a sessão continua. Clique em "Sair" e abra de novo: volta para a entrada.

**Chamada de voz entre duas janelas do app.** Suba um Nexus local (no repositório `ncfcj/nexus`:
`NEXUS_SEGREDO=... cargo run -p nexus-sfu`) e ponha no `.env` do Call o `NEXUS_URL`, o
`NEXUS_SEGREDO` e o `NEXUS_INTERNO` do `.env.example`. Abra duas janelas do app desktop, uma com
`CALL_API_URL=http://127.0.0.1:3000` e outra com `http://localhost:3000` (cada endereço guarda a
sua sessão, como faz o `scripts\teste-compartilhamento-de-tela.ps1`), entre com uma conta em cada
e no mesmo canal de voz. Use fones de
ouvido: as duas janelas usam o mesmo microfone.

**Cadastro e entrada com o código por e-mail.** Ponha `EMAIL_MODE=log` no `.env` e reinicie o
servidor: o código aparece no log dele, e nada é enviado. Sem essa linha, e sem a `RESEND_API_KEY`,
o servidor não pede e-mail nem código.

## API

| Rota | Auth | O que faz |
| --- | --- | --- |
| `GET /health` | | Status da API e do banco |
| `POST /auth/register` | | Cadastro: pede o `login` (privado), o `username` (o `@` público, que também é o primeiro nome exibido), a senha e o `email`. Manda o código e responde 202 com `CodeSent`; a conta só existe depois dele. Num servidor sem envio de e-mail, cria a conta na hora (201) |
| `POST /auth/login` | | Entra pelo `login` ou pelo e-mail. A conta com e-mail recebe um código (202 com `CodeSent`); a conta sem e-mail entra só com a senha (200). 426 para um app antigo, que não sabe pedir o código |
| `POST /auth/verify` | | Recebe `{challenge, code}` do cadastro ou da entrada e abre a sessão |
| `POST /auth/resend` | | Manda outro código do mesmo pedido, de 60 em 60 s |
| `POST /auth/password/forgot`, `POST /auth/password/reset` | | Esqueci a senha: manda o código (202, exista a conta ou não), troca a senha, encerra as outras sessões e abre uma |
| `POST /auth/refresh` | cookie | Troca o refresh token (rotação) e emite um access token novo |
| `POST /auth/logout` | cookie | Revoga a sessão e apaga o cookie (204) |
| `GET /users/@me` | Bearer | Usuário logado |
| `GET /users/@me/account` | Bearer | O login e o e-mail da conta, que só a própria pessoa vê |
| `PUT /users/@me/display-name` | Bearer | Troca o nome exibido |
| `PUT /users/@me/username`, `PUT /users/@me/login` | Bearer | Troca o `@` (uma vez a cada 30 dias; 409 antes disso) ou o login, com a senha. 10 trocas por hora, somando o nome exibido |
| `PUT /users/@me/email`, `POST /users/@me/email/verify` | Bearer | Adiciona ou troca o e-mail (trocar pede a senha) e o confirma com o código |
| `PUT /users/@me/password` | Bearer | Troca a senha e encerra as outras sessões |
| `GET/DELETE /users/@me/sessions`, `DELETE /users/@me/sessions/{id}` | Bearer | Os aparelhos em que a conta está aberta; encerra todos os outros, ou um |
| `GET /users/@me/guilds` | Bearer | Servidores do usuário |
| `GET /users/@me/sounds`, `PUT/DELETE /users/@me/sounds/{join\|leave}` | Bearer | Os seus sons de entrada e saída: lê, troca (corpo: PCM de 16 bits, mono, 24 kHz, até 3 s) e volta ao padrão. 10 trocas por hora |
| `GET /user-sounds/{id}` | Bearer | O PCM de um som, só para quem tem um servidor em comum com o dono |
| `GET/POST /guilds/{id}/sounds`, `GET/PATCH/DELETE /guilds/{id}/sounds/{som}` | Bearer | O quadro de áudios: lista, adiciona (`?name=`; corpo: PCM de 16 bits, mono, 24 kHz, até 5 s; 24 por servidor, 10 por hora), baixa, renomeia e apaga. Qualquer membro adiciona; mudam o som quem o adicionou, o dono e os moderadores autorizados |
| `POST /guilds/{id}/sounds/{som}/play` | Bearer | Toca o som para todos no canal de voz em que você está (`SOUND_PLAY` no WebSocket). Um a cada 3 s; 403 fora da voz, sem som ou de timeout |
| `GET/POST /guilds/{id}/music`, `GET/DELETE /guilds/{id}/music/{faixa}` | Bearer | A biblioteca de músicas: lista, adiciona (`?title=&artist=`; corpo: Opus de `proto::music`, até 10 min; 100 por servidor, e `MAX_MUSIC_MB` somando todos), baixa em pedaços (`?from=<pacote>`) e apaga. Qualquer membro adiciona; apagam quem enviou, o dono e os moderadores autorizados |
| `POST /guilds/{id}/music/player` | Bearer | Um comando (`MusicCommand`) para o player do canal de voz em que você está. 403 fora da voz ou de timeout; 409 com a fila cheia |
| `POST /guilds`, `GET/PATCH/DELETE /guilds/{id}` | Bearer | Cria, vê, renomeia e apaga um servidor (mudanças só para o dono). Até 2 por dono (`MAX_GUILDS_PER_OWNER`); 409 acima disso |
| `GET /guilds/{id}/members`, `DELETE /guilds/{id}/members/@me` | Bearer | Lista os membros e sai do servidor |
| `POST /invites/{code}` | Bearer | Entra no servidor pelo código de convite |
| `GET/POST /guilds/{id}/invites`, `DELETE /guilds/{id}/invites/{code}` | Bearer | Histórico dos convites (os ativos primeiro; os vencidos ficam 30 dias), gera um (uso único ou com prazo, com observação opcional) e revoga (o revogado fica no histórico). Só o dono e os moderadores |
| `GET /friends`, `POST /friends/requests` | Bearer | Amigos e pedidos; pede amizade pelo nome de usuário (201, ou 200 se a outra pessoa já tinha pedido) |
| `POST /friends/requests/{user}/accept`, `DELETE /friends/requests/{user}`, `DELETE /friends/{user}` | Bearer | Aceita, recusa ou cancela um pedido, e desfaz a amizade |
| `GET /dms`, `POST /dms` | Bearer | Conversas privadas, da última mensagem mais recente para a mais antiga; abre (ou devolve) a conversa com um amigo (403 para quem não é amigo). As mensagens usam `/channels/{id}/messages` |
| `POST /dms/{id}/call`, `.../call/accept`, `.../call/decline`, `.../call/end` | Bearer | Chamada privada entre amigos: liga (se o outro já ligava, atende), atende, recusa e desliga (antes de atender, cancela). Sem resposta em 30 s, acaba como perdida. 404 para quem não é da conversa, 403 para quem não é mais amigo, 409 para quem já está em outra chamada |
| `GET/POST /guilds/{id}/channels`, `PATCH/DELETE /channels/{id}` | Bearer | Canais de texto e voz (mudanças só para o dono). Até 2 de cada tipo por servidor (`MAX_CHANNELS_PER_KIND`); 409 acima disso |
| `GET/POST /channels/{id}/messages` | Bearer | Histórico paginado (`before`, `after`, `limit`) e envio de mensagem, com até 4 imagens já enviadas (`images`) |
| `PATCH/DELETE /channels/{id}/messages/{message}` | Bearer | Muda o texto (`content`) ou apaga a mensagem, com as imagens (204). Só quem a escreveu; 403 com a restrição "modificar". Editar também para no timeout e com quem não é mais amigo |
| `POST /channels/{id}/images` | Bearer | Envia uma imagem para uma mensagem: o corpo é um JPEG de até 5 MB, 4096 px de lado e 9 milhões de pixels, e o servidor gera outro ([ADR 0006](adr/0006-imagens-das-mensagens-em-jpeg.md)). A que nenhuma mensagem levar some em 1 hora. 409 sem espaço (`MAX_IMAGES_MB`, e um quinto dele por pessoa) |
| `GET /images/{id}`, `GET /images/{id}/thumb` | Bearer | A imagem inteira e a miniatura, em JPEG, para quem vê o canal; 404 para os outros |
| `POST /ws/ticket` | Bearer | Ticket de uso único (30 s) para abrir o WebSocket |
| `GET /ws?ticket=...` | ticket | WebSocket do chat: `SUBSCRIBE`, `MESSAGE_CREATE`, `MESSAGE_UPDATE`, `MESSAGE_DELETE`, `TYPING_START`, `PRESENCE_UPDATE`, `VOICE_STATE_UPDATE`, `FRIEND_UPDATE`, `FRIEND_PRESENCE`, `DM_TYPING`, `CALL_RING`, `CALL_ACCEPTED`, `CALL_ENDED`, `SOUND_PLAY`, `GUILD_SOUNDS_UPDATE`, `MUSIC_UPDATE`, `GUILD_MUSIC_UPDATE` e heartbeat |
| `POST /channels/{id}/voice/nexus-token` | Bearer | Token do Nexus para entrar no canal de voz (membros, 5 min, até 10 na sala; 409 cheia) ou na sala da conversa privada (os dois, só com a chamada atendida). 404 sem o Nexus configurado |
| `GET /nexus/rtc` | token do Nexus | A sinalização da sala: o server repassa o WebSocket ao Nexus, com ping a cada 20 s |
| `POST /nexus/avisos` | assinatura do Nexus | Entrou e saiu das salas; vira `VOICE_STATE_UPDATE` no WebSocket e encerra a chamada privada que ficou vazia por 20 s |

O access token (JWT, 15 min) vai no corpo da resposta e é enviado como
`Authorization: Bearer`. O refresh token (vale 365 dias a partir do último uso) fica num cookie `HttpOnly` com `Path=/auth`.
Erros respondem `{"code": "...", "message": "..."}`, com os códigos de `proto::ErrorCode`.
Quem não é membro de um servidor recebe 404 nas rotas dele. Os detalhes estão em
`docs/architecture/06-servidores.md` e `docs/architecture/07-websocket.md`.

