# Sons de entrada e saída da sala de voz, escolhidos por cada pessoa

Status: needs-triage
Prioridade: baixa (21) — depende dos sons do servidor
Depende de: sons do servidor, as issues 1 (mixagem local na saída de áudio) e 2 (pipeline de
validação do arquivo). Esta spec reaproveita as duas sem mudar nada nelas, só com limites menores.

## Objetivo

- **Entrada:** quando alguém entra numa sala de voz, toca um som de entrada. Ouvem quem entrou e
  todos que já estavam na sala.
- **Saída:** quando alguém sai, toca um som de saída, **diferente** do de entrada. Ouvem quem saiu
  e todos que continuam na sala.
- **Sons padrão:** dois sons que já vêm no app e são distintos. Um sobe (entrada) e o outro desce
  (saída), para dar para reconhecer sem olhar.
- **Personalização:** cada pessoa pode trocar o próprio som de entrada e o de saída por um áudio
  enviado por ela, nas Configurações, aba Perfil. O que ela escolher é o que **os outros** ouvem
  quando ela entra ou sai, em qualquer servidor. "Voltar ao padrão" apaga o som enviado.
- **Limites:** os sons personalizados são menores que os da mesa de sons:
  - envio de no máximo **256 KB**;
  - duração de no máximo **3 segundos**.
  
  O app ainda corta qualquer som de entrada ou saída em 3 s na hora de tocar, mesmo que um bug no
  servidor deixe passar um maior.

## Como funciona

O app já recebe um `VOICE_STATE_UPDATE` toda vez que alguém entra, sai ou troca de canal de voz
num servidor. O som sai desse evento, sem evento novo nem rota de "tocar".

- **Quem toca:** cada client compara o evento com o canal em que ele mesmo está.
  - Alguém entrou no meu canal, ou fui eu que entrei: toca o som de **entrada** dessa pessoa.
  - Alguém saiu do meu canal, ou fui eu que saí: toca o som de **saída** dessa pessoa.
  - Troca de canal no mesmo servidor: quem ficou no canal antigo ouve a saída, e quem está no
    novo ouve a entrada.
- **Qual som:** o `VoiceState` ganha `join_sound` e `leave_sound`, com o id do som enviado ou
  `null` para o padrão, e `serde(default)`. O servidor lê os dois ids uma vez quando a pessoa
  entra na voz (uma consulta) e os guarda no `VoiceStates`, junto do lugar dela.
- **Retrato não toca nada:** a lista inicial de quem está na voz (`SUBSCRIBED`), que chega ao
  abrir o app ou ao reconectar, só atualiza a tela. Só uma mudança toca. Assim, uma queda de rede
  não faz todos os sons tocarem de uma vez.
- **Som ainda não baixado:** se o som personalizado não estiver no cache local na hora, toca o
  padrão e baixa o personalizado em segundo plano, para a próxima vez. Para quase nunca acontecer,
  o app baixa os sons de quem está na sala assim que entra nela.
- **Mixagem:** pelo mesmo caminho da mesa de sons, o buffer na saída de áudio (issue 1 da spec de
  sons do servidor).

## Escopo inicial

- **Banco:** uma migração com a tabela `user_sounds`:
  - `id` (UUID novo a cada troca), `user_id` e `kind` (`join` ou `leave`, `CHECK`);
  - `pcm` (`bytea`, gerado pelo servidor), `duration_ms` e `created_at`;
  - `UNIQUE (user_id, kind)`: no máximo dois por pessoa, e trocar substitui o anterior na mesma
    transação.
- **Rotas:**
  - `PUT /users/@me/sounds/{kind}`: o corpo é o arquivo bruto;
  - `DELETE /users/@me/sounds/{kind}`: volta ao padrão;
  - `GET /user-sounds/{id}`: o áudio gerado pelo servidor.
- **Proto:** os campos `join_sound` e `leave_sound` no `VoiceState` e no `User` de `/users/@me`.
  O desktop usa o do `User` para mostrar a escolha atual nas Configurações.
- **Desktop:**
  - **na aba Perfil:** dois campos, "Som de entrada" e "Som de saída". Cada um tem "Ouvir",
    "Enviar arquivo..." e "Voltar ao padrão";
  - **na aba Áudio:** as opções de quem escuta, que mudam só o que essa pessoa ouve:
    - "Sons de entrada e saída", ligado por padrão;
    - "Tocar só os sons padrão", desligado por padrão, que ignora os sons enviados pelos outros;
    - o volume desses sons;
  - os sons padrão são gerados pelo próprio código, dois toques curtos de 0,3 s feitos com
    senoides. Assim não há arquivo de áudio para licenciar nem para validar;
  - o cache em `AppData\Local\Call\sons\` (o mesmo da mesa), nomeado pelo UUID.
- **Web (congelada):** ignora os campos novos e não toca nada.

## Segurança do arquivo

**O mesmo pipeline da spec de sons do servidor**, a seção "Segurança do arquivo", inteiro e sem
exceção. Só mudam os limites, passados como parâmetro:

| Limite | Mesa de sons | Entrada e saída |
| --- | --- | --- |
| Corpo enviado | 512 KB | **256 KB** |
| Duração declarada e decodificada | 5 s (para em 5,2 s) | **3 s (para em 3,2 s)** |
| Áudio guardado | WAV 48 kHz mono, ~480 KB | WAV 48 kHz mono, **~288 KB** |

Em resumo, o que esse pipeline garante:

- **Recebimento:**
  - corpo bruto com limite próprio na rota (`413` acima dele);
  - rate limit de 10 trocas por hora por pessoa;
  - o nome do arquivo nunca é usado.
- **Formato pelos bytes:**
  - só WAV, MP3 e OGG Vorbis, reconhecidos pela assinatura;
  - executável, ZIP, HTML, SVG, vídeo e outros formatos de áudio são recusados antes de
    decodificar.
- **Decodificação com limites:**
  - `symphonia` em Rust puro, sem `ffmpeg` nem codec em C;
  - uma faixa só, e de áudio;
  - taxa, canais e duração conferidos no cabeçalho, e de novo durante a decodificação, que para
    ao passar do limite;
  - num `spawn_blocking` com tempo máximo e semáforo;
  - pânico vira `400`;
  - `NaN` e silêncio total são recusados.
- **Re-codificação:** mono, 48 kHz, pico em -1 dBFS e loudness limitada, gravado como WAV gerado
  pelo servidor. Nenhum byte do original é guardado: metadados, imagens e partes de poliglotas
  ficam para trás.
- **Entrega:**
  - só para quem tem um servidor em comum com o dono do som, e `404` para os outros;
  - cache imutável (o id muda a cada troca);
  - os cabeçalhos fixos: `audio/wav`, `nosniff`, `CSP sandbox`, `attachment` e
    `Cross-Origin-Resource-Policy`.
- **No client:** o leitor estrito de WAV do desktop (16 bits, mono, 48 kHz, tamanho declarado
  igual ao real) roda antes de tocar ou guardar, agora com **3,2 s** de limite para esses sons.
  Arquivo recusado é ignorado, e o som padrão toca no lugar.

**Proteção a mais de quem escuta,** porque aqui o som é escolhido por qualquer pessoa, não só pelo
dono ou por moderadores:

- **Volume:** o volume é normalizado pelo servidor. Mesmo um áudio saturado de propósito chega no
  mesmo nível dos sons padrão.
- **Duração:** o corte em 3 s no client vale mesmo que algo falhe no servidor.
- **Fuga:** "Tocar só os sons padrão" deixa cada pessoa ignorar os sons enviados pelos outros.

## Fora do escopo

- **Som por servidor:** um som de entrada diferente em cada servidor.
- **Escolher um som da mesa do servidor** como som de entrada.
- **Silenciar o som de uma pessoa específica:** fica para quando houver um menu por pessoa
  além do volume.
- **Moderação dos sons pessoais:** o dono do servidor não pode apagar o som de entrada de alguém.
  A opção "só os sons padrão" cobre o caso por enquanto.
- **Sons de entrada em chamadas privadas:** entra quando a chamada privada existir, pelo mesmo
  evento.
- **Opus no armazenamento** (ver "Pontos de atenção").

## Pontos de atenção

- **Spam de entra e sai:** entrar e sair em sequência faz todos da sala ouvirem a mesma coisa sem
  parar.
  - O client toca no máximo um som de entrada ou saída por pessoa a cada 5 s, e ignora o resto.
  - Não precisa de regra no servidor, porque cada client decide o que toca.
- **Sala cheia:** numa sala com muitos entrando ao mesmo tempo, os sons se sobrepõem. O mixer
  toca no máximo **3 sons ao mesmo tempo** e descarta os que chegarem depois. Isso vale também
  para a mesa de sons.
- **Espaço no banco:** os sons pessoais crescem com o número de **usuários**, não de servidores.
  Cada um ocupa até ~288 KB, ou ~576 KB por pessoa com os dois. Com 1.000 pessoas personalizando
  os dois, são ~576 MB, demais para o Postgres do plano gratuito.
  - **Antes de liberar,** decidir entre guardar em Opus (~25 KB por som, mas pede a `libopus` em
    C no servidor) ou num object storage. Esta spec é o motivo mais forte para tomar essa decisão
    num ADR.
  - O padrão não ocupa nada, porque é gerado no app.
- **Mudo e sem som:** quem está sem som (deaf) não ouve nada, como na mesa. Quem está só com o
  microfone mudo ouve normalmente.
- **Quem está em outro canal:** não ouve nada, mesmo que veja na lista que alguém entrou.
- **Duas fontes da entrada:** o lugar na voz pode vir do aviso do client e depois do webhook do
  LiveKit. O `VoiceStates::join` já não repete o evento quando a pessoa já está no canal, então o
  som não toca duas vezes. Um teste confirma isso.

## Plano de testes

**Servidor (`server/tests/user_sounds.rs`):**

- os mesmos arquivos maliciosos da mesa de sons, com os limites desta spec. Cada um recebe `4xx`
  e nada é gravado. Somam-se a eles:
  - um MP3 de 3,5 s, que passa no limite da mesa mas não neste;
  - 257 KB de corpo (`413`);
- trocar o som substitui o anterior, e o id antigo passa a dar `404`;
- `DELETE` volta ao padrão: o `VoiceState` seguinte leva `null`;
- quem não tem servidor em comum recebe `404` no `GET /user-sounds/{id}`;
- os cabeçalhos de segurança estão presentes em toda resposta;
- teste de WS: entrar na voz manda o `VOICE_STATE_UPDATE` com o `join_sound` da pessoa, e entrar
  de novo pelo webhook não repete o evento.

**Unidade, no desktop:**

- a decisão de "o que tocar" a partir de um evento: entrou no meu canal, saiu dele, trocou de
  canal, fui eu, outro canal, retrato inicial e reconexão;
- o limite de um som a cada 5 s por pessoa;
- o limite de 3 sons ao mesmo tempo no mixer;
- o corte em 3 s;
- os dois sons padrão são diferentes entre si e duram menos de 0,5 s.

**Script `scripts/teste-desktop-sons-de-entrada.ps1`, com três contas:**

- a ana e a bia estão na sala, e o caio entra: as três ouvem o som de entrada padrão;
- o caio envia um som de entrada próprio, sai e volta: a ana e a bia ouvem o som novo, e a saída
  toca o som de saída padrão;
- a bia liga "só os sons padrão" e passa a ouvir o padrão do caio;
- o caio entra e sai cinco vezes seguidas: toca no máximo um som a cada 5 s;
- um `.exe` renomeado para `.mp3` e um áudio de 10 s dão as mensagens de formato e de duração.

## Issues (a quebrar depois da triagem)

1. **Desktop, sons padrão:** os dois toques padrão gerados no app, a decisão de "o que tocar" a
   partir do `VOICE_STATE_UPDATE` e as opções da aba Áudio. Já entrega a feature sem
   personalização, e só depende da mixagem (sons do servidor, issue 1).
2. **Servidor, sons pessoais:** a tabela, as rotas com o pipeline e os limites desta spec, e os
   ids no `VoiceState`. Depende do pipeline (sons do servidor, issue 2) e do ADR de
   armazenamento.
3. **Desktop, personalização:** os campos na aba Perfil, o cache e o pré-download ao entrar na
   sala.
