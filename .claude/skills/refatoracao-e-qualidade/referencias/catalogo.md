# Catálogo de refatorações

Os nomes em inglês são os do catálogo de Fowler (https://refactoring.com/catalog/), que tem 66 e um exemplo em JavaScript para cada. Aqui estão as que mais servem em Rust, com passos escritos por nós. Os exemplos compilam e rodam. [medido]

Antes de mover código, leia [armadilhas-rust.md](armadilhas-rust.md).

## O ritmo de todas

1. Testes verdes.
2. **Ponha o novo ao lado do velho.** Compila.
3. Passe um uso para o novo. Compila e testa. Repita.
4. Apague o velho.
5. Commit.

Em Rust, o compilador é a lista de tarefas: mude a assinatura e siga os erros. Isso vale para mudança pequena. Quando a lista passa de uns dez lugares, volte ao "novo ao lado do velho", que mantém tudo compilando.

## Extrair função (*Extract Function*)

**Quando:** um trecho precisa de comentário para dizer o que faz, ou mistura regra com I/O.

1. Dê o nome pelo **que** faz, e não por como faz.
2. Copie o trecho. O que ele lê vira parâmetro. O que ele muda e é usado depois vira retorno.
3. Veja o que o trecho solta no fim: trava, arquivo, guarda.
4. Troque o original pela chamada.

Precisa de seis parâmetros e devolve três valores? O corte está no lugar errado, ou falta um tipo. Desfaça.

## Trazer para dentro (*Inline Function*)

**Quando:** o corpo é tão claro quanto o nome, ou uma divisão ruim espalhou a lógica. É o primeiro passo para consertar abstração errada: junte tudo de novo e corte em outro lugar.

## Separar a regra do efeito (*Split Phase*)

**Quando:** decisão, rede, tela e relógio estão na mesma função. É a mais útil para o desktop do Call, porque a regra passa a ter teste. [nosso]

```rust
use std::time::Duration;

#[derive(Debug, PartialEq)]
enum Acao { Espera(Duration), Desiste }

/// A regra: sem rede, sem relógio, sem sorteio.
fn proxima_tentativa(falhas: u32, sorteio: f64) -> Acao {
    const TETO: Duration = Duration::from_secs(30);
    if falhas > 10 { return Acao::Desiste; }
    let base = Duration::from_secs(1 << falhas.min(5)).min(TETO);
    Acao::Espera(base.mul_f64(1.0 + 0.25 * sorteio))
}

// Quem chama dorme, sorteia e conecta. Quem testa só confere valores:
assert_eq!(proxima_tentativa(0, 0.0), Acao::Espera(Duration::from_secs(1)));
assert_eq!(proxima_tentativa(9, 0.0), Acao::Espera(Duration::from_secs(30)));
assert_eq!(proxima_tentativa(2, 1.0), Acao::Espera(Duration::from_secs(5)));
assert_eq!(proxima_tentativa(11, 0.0), Acao::Desiste);
```

## Saídas cedo (*Replace Nested Conditional with Guard Clauses*)

**Quando:** o caminho principal está no fundo de três `if`.

```rust
struct Pessoa { ativa: bool, saldo: Option<i64> }

fn antes(p: Option<&Pessoa>) -> Result<i64, &'static str> {
    if let Some(p) = p {
        if p.ativa {
            if let Some(s) = p.saldo { Ok(s) } else { Err("sem saldo") }
        } else { Err("inativa") }
    } else { Err("não existe") }
}

fn depois(p: Option<&Pessoa>) -> Result<i64, &'static str> {
    let p = p.ok_or("não existe")?;
    if !p.ativa { return Err("inativa"); }
    p.saldo.ok_or("sem saldo")
}

for p in [None, Some(Pessoa { ativa: false, saldo: None }), Some(Pessoa { ativa: true, saldo: None }),
          Some(Pessoa { ativa: false, saldo: Some(1) }), Some(Pessoa { ativa: true, saldo: Some(7) })] {
    assert_eq!(antes(p.as_ref()), depois(p.as_ref()));
}
```

Repare no teste: comparar a versão velha com a nova, em todos os casos, é a prova mais barata de uma refatoração. Apague a velha depois.

## Vários `bool` viram um `enum` (*Replace Primitive with Object*)

**Quando:** existe combinação sem sentido, como `conectando && conectado`.

```rust
#[derive(Debug, PartialEq)]
enum Conexao {
    Fora,
    Entrando { tentativa: u32 },
    Dentro { sala: String },
}

impl Conexao {
    fn texto(&self) -> String {
        match self { // sem `_`: estado novo obriga a passar por aqui
            Self::Fora => "Desconectado".into(),
            Self::Entrando { tentativa: 0 } => "Conectando".into(),
            Self::Entrando { tentativa } => format!("Tentando de novo ({tentativa})"),
            Self::Dentro { sala } => format!("Em {sala}"),
        }
    }
}
assert_eq!(Conexao::Entrando { tentativa: 2 }.texto(), "Tentando de novo (2)");
```

1. Crie o `enum` e um método que o calcula a partir dos `bool`.
2. Passe as leituras para o método, uma a uma.
3. Passe as escritas.
4. Apague os `bool`.

**Não faça** quando os `bool` são independentes. `Moderation`, em `crates/proto/src/guild.rs`, tem quatro permissões que valem em qualquer combinação: está certo como está, mesmo que o lint `struct_excessive_bools` reclame. [nosso]

## Tirar a flag (*Remove Flag Argument*)

**Quando:** a chamada é `desenha(true)`. Se a flag escolhe entre dois comportamentos, faça duas funções com nome. Se ela é um dado que veio de fora e só passa adiante, use um `enum` de duas variantes.

## Juntar parâmetros (*Introduce Parameter Object*)

**Quando:** o mesmo grupo anda junto. O ganho real vem depois: a regra que estava espalhada acha casa no `impl` do tipo novo.

## Mover função ou campo (*Move Function*, *Move Field*)

**Quando:** a função conversa mais com outro módulo do que com o dela.

1. Veja o que mais iria junto. Talvez o que se move é um grupo.
2. Copie para o destino. Troque o corpo antigo por uma chamada ao novo.
3. Passe quem chama, aos poucos. Apague a casca.
4. Em commit só de mudança de lugar, não edite o conteúdo. O revisor confere com `git diff --color-moved`.

## Calcular em vez de guardar (*Replace Derived Variable with Query*)

**Quando:** dois campos precisam concordar. Guarde um e calcule o outro.

```rust
struct Sala { pessoas: Vec<String> }
impl Sala {
    const MAXIMO: usize = 10;
    fn cheia(&self) -> bool { self.pessoas.len() >= Self::MAXIMO } // não existe `cheia: bool` para esquecer
}
assert!(!Sala { pessoas: vec!["Ana".into()] }.cheia());
```

Se o cálculo pesa e a medição prova, guarde, mas num lugar só que muda os dois.

## Separar consulta de mudança (*Separate Query from Modifier*)

**Quando:** a função responde e altera. Quem lê `proximo_id()` não espera que o número ande. **Exceção:** quando conferir e mudar precisam ser um ato só, como tirar da fila ou trocar sob trava.

## Dividir o laço (*Split Loop*)

**Quando:** um laço faz três contas sem relação. Três laços se leem melhor e podem virar três funções. Em caminho quente, meça antes e depois. No debate entre os autores, dividir um laço deixou o exemplo de 3 a 4 vezes mais lento. [artigo: Ousterhout e Martin]

## `match` repetido (*Replace Conditional with Polymorphism*)

Em Rust, a ordem de preferência muda:

1. `enum` e `match` exaustivo num método. É o padrão quando os casos são nossos.
2. Tabela de dados, quando os casos só diferem em valores.
3. `trait`, quando gente de fora acrescenta casos, ou quando o teste precisa trocar a peça.

## Quebrar um `match` gigante de despacho

`Chat::handle`, em `desktop/src/chat.rs`, tinha 1.366 linhas em 23/12/2026, com um braço por mensagem. [medido] Não reescreva de uma vez:

1. Ao mexer num braço longo, extraia **aquele** para um método com nome.
2. Braços do mesmo assunto com campos só deles: crie uma `struct` do assunto, com os campos e um método que trata as mensagens dela.
3. O `match` de fora fica com uma linha por braço. Uma função longa assim não é problema.

## Apagar código morto (*Remove Dead Code*)

Apague em vez de comentar: o git guarda. Antes, veja [o que só parece morto](armadilhas-rust.md#código-que-parece-morto). Depois de apagar, procure o que só ele usava: teste, dependência, texto, migração.

## Qual usar

| Incômodo | Primeira tentativa |
|---|---|
| Não entendo este trecho | Extrair variável com nome; extrair função |
| Não consigo testar | Separar a regra do efeito; passar relógio e sorteio por parâmetro |
| Mudo aqui e esqueço ali | Mover para um lugar só; calcular em vez de guardar |
| Chamada cheia de `true`, `None`, `0` | Tirar a flag; juntar parâmetros |
| Estado impossível acontece | `enum` com os dados dentro |
| Abstração cheia de `if` | Trazer para dentro em cada cliente, apagar o que cada um não usa, cortar de novo |
| Função enorme | Saídas cedo, depois separar fases, depois extrair |

## Fontes

- Catálogo: https://refactoring.com/catalog/
- O que mudou da primeira para a segunda edição: https://www.martinfowler.com/articles/refactoring-2nd-changes.html
- Abstração errada, de Sandi Metz: https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction
- Debate de Ousterhout e Martin: https://github.com/johnousterhout/aposd-vs-clean-code
