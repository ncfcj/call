# Quadro de áudios: sons do servidor tocados para todos na chamada

Status: ready-for-agent
Prioridade: média (20) [palpite] — pedido do Nilton em 24/12/2026; antes era baixa
Depende de: nada. A governança, os sons de entrada e saída e o Nexus, que ela usa, já estão no ar.

Reescrita em 24/12/2026 sobre a versão de antes do Nexus, que se apoiava no LiveKit e decodificava o
arquivo no servidor. As duas coisas mudaram (ver "O que mudou").

## Objetivo

Cada servidor tem um **quadro de áudios**: sons curtos, com nome, que qualquer membro
adiciona. Quem está num canal de voz abre o quadro, clica num som, e todos no mesmo canal o ouvem.

Exemplos:

- **Normal:** a Ana, o Beto e a Cris estão no canal Geral. A Ana clica em "Buzina". Os três ouvem, e
  aparece "Ana tocou Buzina" na chamada.
- **Borda:** o Beto está sem som. Ele não ouve, e os outros ouvem.
- **Falha:** a Cris clica três vezes seguidas. O primeiro toca; o quadro fica apagado por 3 s, e os
  outros dois cliques não fazem nada.

## O que mudou desde a versão anterior

| Antes | Agora | Por quê |
| --- | --- | --- |
| Mixar no `AdmProxy` do WebRTC, em `vendor/` | Somar no `Mixer` do `desktop/src/nexus_voice.rs` | O LiveKit saiu na v0.27.0; a mistura é código nosso |
| O servidor decodifica MP3, WAV e OGG com `symphonia` | O app decodifica e envia PCM; o servidor só confere | É a decisão do ADR 0002, em uso nos sons de entrada e saída |
| WAV de 48 kHz, ~480 KB por som | PCM de 24 kHz, 16 bits e mono, até 240 KB | O mesmo formato do ADR 0002 |
| 8 sons, por causa do Render gratuito | 24 sons | O banco está no servidor de casa |
| Emoji num campo próprio, interruptor para desligar o quadro | Fora | O emoji cabe no nome; cada um pode se calar, e o dono pode apagar |

## Regras

| Regra | Valor | Quem garante |
| --- | --- | --- |
| Sons por servidor | 24 | Servidor, na transação do envio |
| Duração | de 50 ms a 5 s | App avisa; servidor recusa |
| Tamanho | 240.000 bytes | Limite do corpo só nessa rota |
| Nome | de 1 a 32 caracteres, sem caracteres de controle | Servidor |
| Quem adiciona | Qualquer membro, menos em timeout | Servidor (`access.rs`) |
| Quem renomeia e apaga | Quem adicionou o som; o dono; os moderadores, se ele deixar | Servidor (`access.rs`) |
| Quem toca | Qualquer membro que esteja num canal de voz do servidor | Servidor (`VoiceStates`) |
| Quem não toca | Quem está em timeout ou sem som | Servidor |
| Intervalo | Um som a cada 3 s por pessoa | Servidor (`RateLimit`); o app apaga os botões |
| Ao mesmo tempo | 3 sons; o quarto substitui o mais antigo | App |
| Volume | Igual para todos os sons, normalizado no envio | Servidor (o `normalize` de `sounds.rs`) |

- **Mudo pode tocar.** O mudo fecha o microfone, e o quadro não passa por ele. O Discord não deixa,
  mas aqui quem joga mudo também quer brincar.
- **Sem som não toca,** porque a pessoa não ouviria o que está fazendo com os outros.
- O interruptor novo dos moderadores, "Gerenciar os áudios", deixa renomear e apagar os sons dos
  outros. Nasce desligado, como os outros quatro.

## Como o som chega a todos

**Por um aviso, e não pela voz.** O app de quem clica pede ao servidor, o servidor confere as regras
e avisa a todos, e cada app toca a sua cópia do som. O Discord funciona assim: o envio dispara um
evento, e não áudio [1].

```
clique ─ POST .../play ─▶ servidor (confere) ─ SOUND_PLAY ─▶ cada app no canal ─▶ mistura da chamada
```

- **Não estraga o som.** Pelo microfone, o cancelamento de ruído (RNNoise) o trataria como ruído.
- **Cada um controla o que ouve,** com volume próprio.
- **Não gasta banda na hora:** o aviso tem poucas centenas de bytes, e o som já foi baixado.
- **O Nexus não muda.**

O custo: os apps não tocam no mesmo instante. A diferença é a do caminho de cada um até o servidor,
o que não se percebe entre pessoas em casas diferentes.

Quem clicou também só ouve quando o aviso volta. Assim há um caminho só, e o que a pessoa ouve é a
prova de que saiu.

**Alternativa descartada:** publicar o som como mais uma faixa no Nexus. Daria sincronia melhor, mas
pede mudança no Nexus, gasta banda de quem envia e tira o volume próprio do quadro.

### A mistura no app

O som entra no `Mixer`, somado antes do limitador, no `next_stereo`. Isso importa por três motivos:

- **Eco:** a referência do cancelamento de eco (`FarEnd`) é a saída dessa mistura. O `play_once`, que
  toca a entrada e a saída, abre outra saída de áudio e fica fora da referência: quem usa caixa de som
  devolveria o som do quadro aos outros. **Não usar o `play_once` aqui.**
- **Estouro:** o limitador que já existe segura a soma do som com as vozes.
- **Sem som:** o `Playback` já silencia a mistura toda.

A troca de 24 para 48 kHz é feita antes, fora da thread de áudio, que só soma amostras prontas. Quem
compartilha a janela de um jogo não manda o quadro junto, porque a captura pega só o processo dela.

### A cópia local

- Ao entrar num canal de voz, o app pede a lista e baixa os sons que faltam, em
  `%LOCALAPPDATA%\Call\sons\{servidor}\{id}.pcm`. Um quadro cheio dá até 5,8 MB, uma vez por pessoa.
- O id é único por som, então a cópia nunca fica velha. O que saiu da lista é apagado do disco.
- Só o que está tocando fica na memória: até 1 MB por som, no máximo três.
- Som pedido que ainda não chegou: toca se terminar de baixar em até 2 s; depois disso, é descartado.
- O app corta em 5 s o que ler, mesmo que o arquivo ou o servidor diga outra coisa.

## Telas

**Tocar.** Um botão "Quadro de áudios" nos controles da faixa da chamada (`call_controls`), só em
canal de servidor. Ele abre um painel acima dos controles:

```
┌ Quadro de áudios ─────────────────────── ✕ ┐
│ [ Buzina   ] [ Aplausos ] [ Grilo    ]     │
│ [ Que isso ] [ Tambor   ] [ 🎉 Festa ]     │
│ Volume para mim  ────●───  80%             │
│ Adicionar áudio…                           │
└────────────────────────────────────────────┘
```

- Um botão por som, em ordem alfabética, com o nome inteiro na dica se não couber. Alvo de 32 px ou
  mais de altura.
- O painel fica aberto depois do clique. Esc e clique fora fecham, como nos outros diálogos.
- O nome de quem tocou aparece por 3 s na faixa da chamada: "Ana tocou Buzina". É o que segura o
  abuso: todos veem quem foi.
- "Adicionar áudio…" aparece para todos, menos em timeout, e leva à tela abaixo.

| Estado | O que mostra |
| --- | --- |
| Carregando | "Carregando os áudios…" |
| Vazio | "Nenhum áudio ainda." e "Adicionar áudio…" |
| Cheio | "Adicionar áudio…" apagado, e "24 de 24: apague um para adicionar outro" |
| Esperando os 3 s | Botões apagados |
| Você está sem som | Botões apagados e "Ative o som para usar o quadro" |
| Lista não carregou | O erro e "Tentar de novo" |

**Gerenciar.** Em Configurações > Servidor, uma seção "Quadro de áudios" para todos os membros:

- a contagem ("7 de 24") e "Adicionar áudio…", que aceita mp3, wav, ogg, opus e flac;
- antes de enviar: o nome, preenchido com o do arquivo, e "Ouvir", que toca só para a pessoa;
- em cada som: quem adicionou e "Ouvir";
- nos seus sons, ou em todos para quem gerencia: "Renomear" e "Apagar", este com confirmação, porque
  não tem volta;
- as recusas dizem o que fazer: "O áudio tem 8,2 s, e o limite é 5 s. Corte o trecho e envie de
  novo."

**Ouvir.** Em Configurações > Áudio, "Volume do quadro de áudios", o mesmo do painel, de 0 a 100% e
com 100% de padrão. Em 0%, a pessoa não ouve o quadro. Fica no `config.txt`.

## Servidor

**Migração `guild_sounds`:** `id` (UUID), `guild_id` (apaga em cascata), `name`, `pcm` (`BYTEA`),
`created_by` (vira nulo se a conta sair) e `created_at`. E a coluna `mods_can_manage_sounds` em
`guilds`, com padrão `false`.

O limite de 24 é contado com a linha do servidor travada (`SELECT ... FOR UPDATE`), na transação do
`INSERT`. Sem isso, dois envios juntos passariam dele.

| Rota | Quem | O que faz |
| --- | --- | --- |
| `GET /guilds/{id}/sounds` | Membro | A lista, com quem adicionou e sem o áudio |
| `POST /guilds/{id}/sounds?name=` | Membro, fora de timeout | Envia; o corpo é o PCM |
| `PATCH /guilds/{id}/sounds/{som}` | Quem adicionou ou gerencia | Renomeia |
| `DELETE /guilds/{id}/sounds/{som}` | Quem adicionou ou gerencia | Apaga |
| `GET /guilds/{id}/sounds/{som}` | Membro | O PCM, com os cabeçalhos do `GET /user-sounds/{id}` |
| `POST /guilds/{id}/sounds/{som}/play` | Membro na voz | Toca no canal em que a pessoa está |

- Quem não é membro recebe `404`, como nas outras rotas. O canal vem do `VoiceStates`, nunca do app:
  ninguém toca num canal em que não está.
- Envio: 10 por hora por pessoa. Enviar e apagar entram no `moderation_log`.
- **Eventos:** `SOUND_PLAY {guild_id, channel_id, sound_id, user_id}`, que só toca em quem está
  naquele canal por este aparelho; e `GUILD_SOUNDS_UPDATE {guild_id}`, para pedir a lista de novo.
- O `Moderation` do `proto` ganha `manage_sounds` com `serde(default)`, para o app novo ler um
  servidor antigo.
- `check_pcm`, `from_pcm` e `prepare` passam a receber o limite: hoje os 3 s são fixos.

**Ordem de publicar:** primeiro o servidor, depois o app. Os apps antigos ignoram eventos novos: quem
não atualizou só não ouve.

## Segurança

Vale o ADR 0002: nenhum byte do arquivo original chega ao servidor, só amostras. Não há formato para
explorar, nem metadado ou arquivo disfarçado. O arquivo é aberto no computador de quem o escolheu,
pelo `ringtone::decode`, que já limita tamanho, taxa, canais e duração.

O que a validação não vê é o conteúdo. Como qualquer membro adiciona, a
lista mostra quem enviou cada som, o registro guarda isso mesmo depois de apagado, o dono e os
moderadores autorizados apagam, e cada pessoa pode zerar o volume.

## Pontos de atenção

- **Barulho demais** é a queixa conhecida no Discord, onde há pedidos de intervalo entre os sons [3].
  Aqui há os 3 s por pessoa, o nome de quem tocou e o volume. Se não bastar, o próximo passo é um
  intervalo por canal.
- **Uma pessoa enchendo o quadro:** as 24 vagas são de todos, sem cota por pessoa. O dono apaga o que
  sobrar; se virar problema, entra uma cota.
- **Banco e backup:** um servidor cheio ocupa 5,8 MB, e o `pg_dump` diário leva isso junto. Cinquenta
  servidores cheios dariam ~290 MB, o ponto em que o ADR 0002 manda rever o formato.
- **Agudos:** 24 kHz guarda até 12 kHz. Basta para efeito e fala; um prato de bateria perde brilho. Se
  incomodar no teste, 48 kHz dobra o tamanho.
- **Direito autoral:** trechos de música e de filmes são de quem os fez. O app não vem com sons
  prontos.

## Fora do escopo

- Chamada privada, que não pertence a servidor nenhum.
- Android: entra com a voz do app (etapa 2 da spec dele), pelos mesmos eventos.
- Cortar o áudio dentro do app. É a melhoria que mais ajudaria depois.
- Atalho de teclado por som, favoritos, volume por som e sons usados em outros servidores.
- Navegador.

## Referências

Do Discord: 8 sons por servidor de graça e até 48 com impulsos, volume próprio nas configurações, e
quem está sem som não ouve [2]; arquivo de até 512 KB e 5,2 s, e quem toca precisa estar no canal,
sem mudo e sem ensurdecer [1].

1. <https://docs.discord.com/developers/resources/soundboard>
2. <https://support.discord.com/hc/articles/12612888127767>
3. <https://support.discord.com/hc/es/community/posts/13765567889943-Allow-admins-to-limit-soundboard-usage-using-a-cooldown>

## Plano de testes

**Servidor (`server/tests/guild_sounds.rs`):**

- membro comum envia, renomeia e apaga os seus, e não mexe nos dos outros; em timeout, nada disso;
- moderador mexe nos dos outros só com o interruptor; o dono, sempre;
- o 25º som é recusado, também com dois envios ao mesmo tempo;
- PCM acima de 5 s, com byte sobrando, curto demais ou em silêncio é recusado, e nada é gravado;
- corpo acima do limite dá `413`; nome vazio, longo ou com caractere de controle é recusado;
- quem não é membro recebe `404` em todas as rotas; som de outro servidor também dá `404`;
- tocar fora da voz, na voz de outro servidor, em timeout ou sem som é recusado; mudo toca;
- dois toques em menos de 3 s: o segundo dá `429`;
- o `SOUND_PLAY` sai com o canal de quem tocou, e apagar o servidor apaga os sons.

**App, em testes de unidade:**

- só toca o aviso do canal em que este aparelho está;
- a mistura soma o som, aplica o volume, termina sozinha e, no quarto som, larga o mais antigo;
- o som do quadro aparece na referência do eco;
- o corte em 5 s, e a limpeza das cópias que saíram da lista;
- um servidor antigo, sem `manage_sounds`, é lido como desligado.

**À mão, com dois PCs:**

- os dois ouvem o som, e quem está em outro canal não ouve;
- com caixa de som, o outro lado não ouve o som voltar;
- tocar durante um jogo compartilhado não picota a voz nem repete o som.

## Etapas

1. **Servidor (feita em 24/12/2026):** `proto`, migração, rotas, regras, eventos e testes. Pode ir ao
   ar sozinha.
2. **App, tocar (feita em 25/12/2026):** o painel, a cópia local, a mistura, o volume e o nome de
   quem tocou, que também aparece na barra lateral para quem está em outra tela.
3. **App, gerenciar (feita em 25/12/2026):** a seção em Configurações > Servidor e o interruptor dos
   moderadores.

A 2 e a 3 saem na mesma versão, a 0.31.0: sem a 3, não há som para tocar. O servidor sobe antes.
Falta o teste à mão com dois PCs, acima.

## Decisões

- **Quem adiciona sons:** qualquer membro. Escolha do Nilton em 24/12/2026.

A confirmar, com o texto acima já na recomendação:

1. **Quem adicionou também renomeia e apaga o próprio som?** Sim.
2. **5 segundos e 24 sons bastam?** São constantes num lugar só, fáceis de mudar até sair a primeira
   versão.
3. **Quem está mudo pode tocar?** Sim, ao contrário do Discord.
