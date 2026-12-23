# Ponta a ponta, interface e desempenho

O teste de ponta a ponta usa o sistema montado, como a pessoa usa. É o que mais convence e o que mais custa: demora, falha por motivo alheio e não diz onde quebrou. **Tenha poucos, e só dos caminhos que não podem quebrar.**

## Quais caminhos

Para o Call, os candidatos são estes. Os outros casos descem para integração ou unitário.

1. Criar conta, entrar, reabrir já logado.
2. Mandar mensagem e a outra pessoa receber na hora.
3. Entrar na voz, ouvir, cair a rede e voltar.
4. Transmitir a tela e outra pessoa ver.
5. Atualizar o aplicativo a partir da versão anterior.

## Como fazer sem sofrer

- **Dado próprio por execução:** usuário e servidor com sufixo sorteado. Nada de conta fixa que outro teste muda.
- **Prepare pela API, confira pela interface.** Só o passo em teste passa pela tela.
- **Espere a condição**, nunca um tempo. Veja [instaveis.md](instaveis.md).
- **Procure o elemento como a pessoa procura:** pelo texto ou pelo papel, não pela posição.
- **Uma falha tem de explicar a si mesma:** guarde log dos dois lados, captura de tela e a versão. Sem isso, ninguém investiga.
- **Dono:** teste grande sem responsável apodrece. [livro]
- Menos passos por teste. Um fluxo de 30 passos com 99% de acerto em cada um passa só 74% das vezes.

## Interface

A melhor forma de testar tela é ter pouca coisa nela. Deixe a decisão fora do *widget*: a tela recebe um retrato pronto e devolve ações. Assim quase tudo vira teste unitário, e sobra conferir que o botão certo está ligado na ação certa.

**Desktop (`iced`).** O crate `iced_test`, da mesma versão do `iced`, monta a tela sem janela, acha por texto, clica, digita e devolve as mensagens. O Call ainda não o usa. [oficial]

```rust
use iced::widget::{button, column, text};
use iced_test::simulator;

#[derive(Debug, Clone, PartialEq)]
enum Msg { Entrar }

fn tela(ocupado: bool) -> iced::Element<'static, Msg> {
    let b = button(text("Entrar"));
    column![text("Bem-vindo"), if ocupado { b } else { b.on_press(Msg::Entrar) }].into()
}

let mut ui = simulator(tela(false));
ui.click("Entrar").unwrap();
assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Msg::Entrar]);

let mut ui = simulator(tela(true));
ui.click("Entrar").unwrap();
assert_eq!(ui.into_messages().count(), 0, "ocupado, o botão não faz nada");
assert!(ui_tem(tela(true), "Bem-vindo"));

fn ui_tem(e: iced::Element<'static, Msg>, t: &'static str) -> bool { simulator(e).find(t).is_ok() }
```

Cuidado com `snapshot().matches_hash(...)` e `matches_image(...)`: **se o arquivo de referência não existe, eles criam um e devolvem `true`**. Um arquivo esquecido fora do commit passa sempre no CI. [oficial] Imagem também muda com fonte e versão da biblioteca, então use para poucas telas.

**Android (Compose).** Os testes de tela do Call rodam sem emulador, com Robolectric, contra um `FakeApp`. [nosso]

- O Compose sincroniza sozinho antes de cada ação e conferência, com relógio virtual. Para trabalho de fora dele, use `waitUntil`. [oficial]
- Para animação, `mainClock.autoAdvance = false` e avance à mão. [oficial]
- O Robolectric não é um aparelho: não tem tela real nem todas as APIs, e não serve para `WebView`, janelas do sistema ou visual exato. [oficial] Câmera, som, segundo plano e bateria se conferem no celular.
- Antes de publicar, teste o **APK de release**. A redução de código pode quebrar o que o de depuração não mostra.

**Aplicativo de verdade.** Áudio, placa de vídeo, várias telas, antivírus e o instalador só se provam no Windows. O Call tem roteiros em `scripts/teste-desktop-*.ps1`: ajude quem testa com passos numerados e o resultado esperado em cada um. [nosso]

## Teste exploratório

Uma pessoa curiosa acha o que nenhum roteiro previu. Dê um alvo e um tempo: "30 minutos tentando quebrar a chamada trocando de rede". Anote o que fez. **Cada defeito achado vira teste automático**, no menor nível que o reproduza. [artigo]

## Desempenho e carga

| Tipo | Pergunta |
|---|---|
| Fumaça | Aguenta uma carga mínima? O roteiro funciona? |
| Média | Como fica num dia normal? |
| Estresse | E no pico? |
| Salto | E se todo mundo entrar ao mesmo tempo? |
| Resistência (*soak*) | Depois de horas, a memória subiu? |
| Ruptura | Onde quebra, e como quebra? |

Os tipos são os da Grafana. [oficial]

- **Escreva o limite antes de medir:** "p95 abaixo de 200 ms com 50 pessoas". Sem limite, é medição, não teste.
- Olhe p95, p99 e o máximo. A média esconde a travada.
- **Taxa fixa, e não usuário que espera.** Se o robô só manda o próximo pedido quando recebe o anterior, um servidor lento recebe menos carga e parece melhor do que é. Chama-se *omissão coordenada*. Use o modelo aberto (`constant-arrival-rate` no k6). [oficial]
- Quem gera a carga não pode ser o gargalo, nem disputar a máquina com o servidor.
- **No CI compartilhado, o tempo varia demais para barrar PR.** Conte instruções, com `gungraun` (o antigo `iai-callgrind`), ou use folga grande. O Nexus faz a segunda opção em `crates/nexus-sfu/tests/atraso.rs`: o teste do CI tem folga, e a tabela completa roda à mão com `--ignored`. [nosso]
- Vazamento: rode uma hora e compare o meio com o fim, e não o começo com o fim.

## Depois de publicar

Alguns defeitos só existem em produção.

- **Fumaça logo após o deploy:** `/health`, entrar, mandar uma mensagem. Falhou, volta a versão. O deploy do Call confere a saúde e volta sozinho. [nosso]
- **Sonda:** a mesma conferência, a cada poucos minutos, só com leitura.
- **Entrega gradual** e comparação das métricas da versão nova com as da antiga.
- **Ensaie a volta.** Restaurar o backup e voltar a versão são testes também. A versão volta, mas a migração do banco não: a anterior tem de funcionar com o banco já migrado.

## Fontes

- *Software Engineering at Google*, capítulo 14: https://abseil.io/resources/swe-book/html/ch14.html
- `iced_test`: https://docs.rs/iced_test/0.14.0
- Sincronização no Compose: https://developer.android.com/develop/ui/compose/testing/synchronization
- Robolectric: https://developer.android.com/training/testing/local-tests/robolectric
- Estratégia de testes no Android: https://developer.android.com/training/testing/fundamentals/strategies
- Tipos de teste de carga: https://grafana.com/load-testing/types-of-load-testing
- Modelo aberto e fechado: https://grafana.com/docs/k6/latest/using-k6/scenarios/concepts/open-vs-closed/
- Regressão por contagem: https://gungraun.github.io/gungraun/latest/html/regressions.html
- Pirâmide na prática, sobre teste exploratório: https://martinfowler.com/articles/practical-test-pyramid.html
