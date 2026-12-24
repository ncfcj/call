# O roteiro no Call e no Nexus

Comandos e caminhos conferidos em 23/12/2026, na v0.28.1. Se algo aqui divergir do `CLAUDE.md` ou de `docs/`, eles valem.

- [Passo 1: onde está o contexto](#passo-1-onde-está-o-contexto)
- [Passo 2: como procurar](#passo-2-como-procurar)
- [Passo 3: o que quebra neste projeto](#passo-3-o-que-quebra-neste-projeto)
- [Passo 4: onde pôr o código](#passo-4-onde-pôr-o-código)
- [Passo 5: como testar](#passo-5-como-testar)
- [Passo 6 e entrega](#passo-6-e-entrega)
- [Exemplo completo](#exemplo-completo)

## Passo 1: onde está o contexto

| Quero saber | Leia |
|---|---|
| O que foi pedido e decidido | `.scratch/<feature>/spec.md` e `issues/`. No topo, a linha `Status:` |
| O que vem antes do quê | `.scratch/BACKLOG.md` |
| Como cada parte funciona | `docs/architecture/` (o `README.md` é o índice) |
| Por que foi decidido assim | `docs/adr/`, e o `docs/adr/` do Nexus |
| Como rodar e os testes manuais | `docs/desenvolvimento.md` |
| O que barra um PR | `docs/qualidade.md` |
| O que o usuário já percebeu mudar | `CHANGELOG.md` |

`needs-info` ou `needs-triage` no `Status:` quer dizer que ainda há decisão em aberto. É pergunta, não código.

## Passo 2: como procurar

No Call, busca em código passa pelo CodeGraph. O hook barra `grep` e `find` em `.rs`.

```bash
codegraph query typing                       # símbolos pelo nome
codegraph explore "espera entre reconexões"  # uma área, com o código e as chamadas
codegraph callers typing_label               # quem chama
codegraph impact Backoff                     # o que é afetado
codegraph affected crates/core/src/ui.rs     # testes ligados ao arquivo
```

Numa máquina sem ele, instale e crie o índice (segundos):

```bash
npm install -g @colbymchenry/codegraph && CODEGRAPH_TELEMETRY=0 codegraph init
```

**Ele não vê tudo.** Em 23/12/2026, `codegraph callers typing_label` listou as funções da web e do Android, mas do desktop só o `import`: a chamada real, dentro de expressões aninhadas do iced, ficou de fora. Arquivo que aparece só como `[imports]` provavelmente usa. Abra-o e deixe o compilador dar a palavra final.

**Texto literal**, como um código de erro ou uma chave de configuração, também não aparece nele. Use `git log -S'rate_limited' --oneline --name-only`, que mostra os commits e os arquivos onde o texto entrou ou saiu. Num clone de histórico curto, rode antes `git fetch --unshallow`.

O que mais procurar:

- Markdown, SQL, YAML e scripts: `grep` comum em `.scratch`, `docs`, `migrations`, `deploy` e `scripts`.
- Trabalho em andamento: `gh api 'repos/ncfcj/call/pulls?state=open&per_page=100' --jq '.[] | "\(.number) \(.title)"'`. Há sempre várias frentes ao mesmo tempo.
- O outro repositório: voz, tela e câmera podem já estar resolvidos no Nexus.

## Passo 3: o que quebra neste projeto

Servidor e app **não** são atualizados juntos. O servidor sai por deploy. O app de cada pessoa se atualiza quando ela o abre. Sempre há app antigo com servidor novo e, por um tempo, o contrário.

| Superfície | Regra que já é seguida |
|---|---|
| `crates/proto` | Campo novo entra com `#[serde(default)]`. O exemplo é o `camera` em `VoiceStateUpdate`: ausente num app antigo quer dizer "não" |
| Nome de campo que o servidor **recebe** | O antigo continua aceito. O login usa `#[serde(alias = "username")]`, porque os apps antigos mandam `username` |
| `ErrorCode` | Código que o app não conhece vira `Unknown`, e a mensagem continua aparecendo. Confira se algum app compara com o código que você vai mudar |
| Evento novo do WebSocket | Apps antigos ignoram o que não conhecem. Confira o que a pessoa com app antigo vê |
| `migrations/` | Rodam sozinhas quando o servidor sobe. Nunca edite uma já publicada. Pense na volta: a versão anterior do servidor funciona com o banco novo? |
| Configuração local do app | Sem a linha, vale o padrão de sempre. Foi assim com os sons de mensagem |
| `crates/core` | Desktop, Android (`crates/mobile`) e web usam. Mudou uma função, mudou nos três. A web está congelada: recebe só correção |
| Nexus | O Call aponta para um commit fixo em `desktop/Cargo.toml`, e o `str0m` do `Cargo.toml` da raiz usa o mesmo. Os dois mudam juntos |
| Nexus, `nexus-proto` | Cliente e servidor de mídia também se atualizam em momentos diferentes |
| Deploy | Se o app novo depende de campo novo do servidor, o servidor sai primeiro |

O servidor não registra a versão do app de quem se conecta (em 23/12/2026). Não dá para provar pelo log que uma versão antiga sumiu.

No Nexus, só o `nexus-transporte` conhece a biblioteca WebRTC. Precisar dela em outro crate é sinal de que o plano está errado.

## Passo 4: onde pôr o código

- Regra sem interface, usada por mais de um app: `crates/core`, como função pura.
- Contrato: `crates/proto`, só tipos e `serde`.
- Permissão e regra de negócio do servidor: no servidor, mesmo que o app também esconda o botão.
- Mídia: no Nexus.
- Decisão do desktop que não depende da tela: função pura ao lado, testada. O exemplo é a `message_sounds` em `desktop/src/chime.rs`.
- `unsafe`, `todo!`, `dbg!` e `println!` são barrados pelas regras do workspace. Exceção leva `#[allow]` no lugar, com o motivo.
- Tudo em português nos comentários, documentos e commits. No Nexus, os nomes no código também.

O reaproveitamento já é costume da casa: as mensagens privadas não ganharam tabelas nem rotas de mensagem próprias. São canais sem servidor, e o histórico, a paginação e o expurgo vieram prontos (`docs/adr/0001`).

## Passo 5: como testar

Durante o trabalho, só a área. Antes de entregar, os portões:

```bash
cargo test -p call-core typing_label         # um teste
cargo test -p call-core -p proto             # a área
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                       # precisa do Postgres e de DATABASE_URL
cargo clippy -p web --target wasm32-unknown-unknown -- -D warnings   # se mexeu na web ou no core
cargo deny check                             # se mexeu em dependência
git diff origin/main...HEAD > pr.diff && cargo mutants --workspace --in-diff pr.diff
```

O último é o que mais pega: o CI troca operadores e valores nas linhas do PR, e falha se nenhum teste perceber. Ele não cobre `desktop/` nem `web/`, e por isso a regra vai para uma função pura no `core`. Não deixe o `pr.diff` entrar no commit.

O que é de tela, som ou dois computadores tem roteiro em `scripts/teste-*.ps1`, no Windows. Funcionalidade nova de interface ganha o seu. Para um ajuste pequeno, bastam duas linhas no relato dizendo o que abrir e o que esperar. Quem roda é o usuário: diga que ainda falta.

**Postgres:** é usado pelos testes do servidor e por parte dos do `crates/mobile`. O `docker compose up -d` o sobe. Banco criado à mão precisa ser UTF-8.

**Desktop no Linux:** compila com os cabeçalhos do ALSA (`apt-get install libasound2-dev`), como faz o CI. Sem eles, diga que não compilou.

**Sem acesso ao Nexus no build:** o Call baixa o Nexus, que é privado. Numa máquina com os dois clones e sem a chave, aponte o git para o clone local, só naquele terminal:

```bash
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=url./caminho/do/nexus/.git.insteadOf \
       GIT_CONFIG_VALUE_0=https://github.com/ncfcj/nexus
```

No Nexus, `cargo test --workspace`. Mudança no comportamento da conexão ganha teste em `crates/nexus-transporte/tests/contrato.rs`.

## Passo 6 e entrega

Depois da revisão, e fora dos seis passos:

- [ ] `docs/architecture/` acompanha o código. Diagrama velho engana mais que diagrama nenhum.
- [ ] A spec ou issue tem o `Status:` certo, e o item do backlog também.
- [ ] Se o PR sobe a versão, a linha dele está no `CHANGELOG.md`, escrita para quem usa, em até 5 itens por versão. Se não sobe, sugira a linha no relato.
- [ ] O repositório do Call é **público**: sem IP, usuário, segredo ou dado de pessoa no diff, nos testes e no texto do PR.
- [ ] O PR diz o que foi conferido e o que falta conferir no Windows.

## Exemplo completo

Pedido: "Quando muita gente digita ao mesmo tempo, o aviso fica enorme. Mostra só três nomes." O código e os resultados abaixo foram rodados de verdade num clone à parte. A mudança não está no app.

**1. Contexto.** O aviso é "Ana, Bia estão digitando...". Falta saber o que aparece no lugar dos outros nomes: some, "e mais 2" ou "várias pessoas". É fácil de trocar depois, então não trava: escolho "e mais 2" e aviso.

**2. Busca.** `codegraph query typing` mostra a `typing_label`, em `crates/core/src/ui.rs`. Ela já monta o texto para o desktop, o Android e a web. Nada a criar: a mudança cabe nela.

**3. Plano.** "Mudo só a `typing_label`: com quatro ou mais, três nomes e a contagem do resto. Um, dois e três continuam iguais, e ninguém digitando continua sem aviso. Vale para os três apps de uma vez. Nenhum dado nem contrato muda." Nada quebra, então não há o que perguntar.

**4. Código.** Um caso a mais no `match`. Sem constante configurável e sem parâmetro de limite, porque ninguém pediu:

```rust
[first, second, third, rest @ ..] if !rest.is_empty() => {
    Some(format!("{first}, {second}, {third} e mais {} estão digitando...", rest.len()))
}
```

**5. Testes.** No teste que já existe, entram três casos: com três nomes (a borda, que não muda), com quatro ("e mais 1") e com cinco ("e mais 2"). Com o código antigo, o de quatro nomes falha, e o de três passa, como deveria. Com o novo, passam todos.

**6. Revisão.** O pedido foi atendido, e o diff tem uma regra e seus testes. O `cargo fmt --check` reclamou de uma linha longa no teste, que foi corrigida. O comentário da função também precisa citar o caso novo.

**Relato.** "Com quatro ou mais pessoas digitando, o aviso mostra três nomes e 'e mais N'. Vale para desktop, Android e web, porque a regra é uma só. Testado com um, dois, três, quatro e cinco nomes. Não conferi na tela. Escolhi 'e mais N' no lugar dos nomes que sobram: se preferir 'várias pessoas', é uma linha."
