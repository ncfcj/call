# Propriedades, fuzzing e modelos

O teste de exemplo confere os casos em que você pensou. Estes conferem os outros.

## Teste de propriedade

Você escreve uma regra que vale para **toda** entrada. A ferramenta sorteia entradas, e quando acha uma que quebra, encolhe até a menor.

```rust
use proptest::prelude::*;

/// Junta repetidos seguidos: [7, 7, 3] vira [(7, 2), (3, 1)].
fn comprime(v: &[u8]) -> Vec<(u8, u32)> {
    let mut saida: Vec<(u8, u32)> = Vec::new();
    for &b in v {
        match saida.last_mut() {
            Some((ultimo, n)) if *ultimo == b => *n += 1,
            _ => saida.push((b, 1)),
        }
    }
    saida
}
fn abre(v: &[(u8, u32)]) -> Vec<u8> {
    v.iter().flat_map(|&(b, n)| std::iter::repeat_n(b, n as usize)).collect()
}

proptest! {
    // Poucos valores diferentes, para haver repetição de verdade.
    #[test]
    fn ida_e_volta(v in prop::collection::vec(0u8..4, 0..200)) {
        prop_assert_eq!(abre(&comprime(&v)), v);
    }

    #[test]
    fn vizinhos_sao_diferentes(v in prop::collection::vec(0u8..4, 0..200)) {
        let c = comprime(&v);
        prop_assert!(c.windows(2).all(|p| p[0].0 != p[1].0));
    }
}
```

**Onde a propriedade aparece sozinha** (30 entrevistas na Jane Street [artigo]):

| Tipo | Exemplo no nosso caso | Quantos citaram |
|---|---|---|
| Comparar com um modelo ou com outra versão | Fila otimizada contra um `VecDeque` simples | 17 de 30 |
| Ida e volta | Codificar e decodificar um pacote | 11 de 30 |
| Lei ou invariante | O buffer nunca passa do limite | 11 de 30 |
| Não quebra | Qualquer sequência de bytes devolve `Err`, nunca `panic` | 7 de 30 |

Ajuda mais quando a interface é simples e a implementação é complicada.

**Modelo primeiro.** Num experimento de John Hughes com oito defeitos plantados, propriedades de modelo precisaram em média de 5,8 casos para achar o defeito, contra 56 das metamórficas e 77 das de pós-condição. Só conferir que a estrutura continua válida deixou passar cinco dos oito. [artigo] Na dúvida: escreva a versão lenta e óbvia no teste e compare.

**Cuidados**

- **Olhe o que está sendo sorteado.** Chave sorteada entre 4 bilhões nunca se repete, e o caso "já existe" não é testado. Estreite a faixa.
- **Sorteio não acha a agulha.** `i64::MIN` quase nunca sai. Bordas continuam com teste de exemplo. [oficial]
- `prop_assume!` descarta demais: prefira uma estratégia que já gere entrada válida.
- O padrão são 256 casos por teste (`PROPTEST_CASES` muda). [oficial]
- A falha fica gravada em `proptest-regressions/`. **Faça commit desses arquivos**: eles repetem a falha para todo mundo. [oficial] Como guardam a semente, e não o valor, copie também o caso encolhido para um teste de exemplo com nome.

## Máquina de estados

Sorteie uma **sequência de operações** e aplique na coisa real e no modelo, comparando depois de cada passo:

```rust
use proptest::prelude::*;
use std::collections::VecDeque;

#[derive(Debug, Clone)]
enum Op { Poe(u8), Tira, Limpa }

/// Anel de tamanho fixo. Cheio, descarta o mais velho.
struct Anel { dados: [u8; 4], inicio: usize, n: usize }
impl Anel {
    fn novo() -> Self { Self { dados: [0; 4], inicio: 0, n: 0 } }
    fn poe(&mut self, v: u8) {
        if self.n == 4 { self.tira(); }
        self.dados[(self.inicio + self.n) % 4] = v;
        self.n += 1;
    }
    fn tira(&mut self) -> Option<u8> {
        if self.n == 0 { return None; }
        let v = self.dados[self.inicio];
        self.inicio = (self.inicio + 1) % 4;
        self.n -= 1;
        Some(v)
    }
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![5 => any::<u8>().prop_map(Op::Poe), 3 => Just(Op::Tira), 1 => Just(Op::Limpa)]
}

proptest! {
    #[test]
    fn o_anel_se_comporta_como_a_fila(ops in prop::collection::vec(op(), 0..50)) {
        let (mut real, mut modelo) = (Anel::novo(), VecDeque::new());
        for o in ops {
            match o {
                Op::Poe(v) => {
                    real.poe(v);
                    if modelo.len() == 4 { modelo.pop_front(); }
                    modelo.push_back(v);
                }
                Op::Tira => prop_assert_eq!(real.tira(), modelo.pop_front()),
                Op::Limpa => { real = Anel::novo(); modelo.clear(); }
            }
            prop_assert_eq!(real.n, modelo.len());
        }
    }
}
```

Serve muito bem para fila de quadros, buffer de áudio, reordenação de pacotes e conexão.

## Fuzzing

O fuzzer muta bytes e usa a cobertura para guiar a busca. Roda por minutos ou horas e acha `panic`, estouro e laço sem fim. **Use em todo código que lê bytes que vêm de fora**: pacote da rede, arquivo enviado, imagem, som.

```text
cargo install cargo-fuzz          # precisa do nightly
cargo fuzz init
cargo fuzz add le_pacote
cargo +nightly fuzz run le_pacote -- -max_total_time=60
```

```text
// fuzz/fuzz_targets/le_pacote.rs
#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|dados: &[u8]| { let _ = meu_crate::le_pacote(dados); });
```

- Se o formato tem estrutura, derive `Arbitrary` e receba o tipo no lugar de `&[u8]`. Bytes soltos param na primeira validação. [oficial]
- **Fuzzing diferencial:** a mesma entrada na versão rápida e na de referência, e as saídas têm de bater.
- A entrada que quebrou fica em `fuzz/artifacts/`. Ela vira um teste comum antes da correção.
- No CI, alguns minutos por alvo servem de fumaça (o exemplo oficial usa 300 s). A busca longa é agendada. [oficial]

**Qual escolher:** propriedade para lógica com regra conhecida, dentro do `cargo test`. Fuzzing para entrada hostil. `for` sobre tudo quando o espaço é pequeno: um `u8` tem 256 valores, e um laço confere todos.

## Fontes

- Livro do proptest: https://altsysrq.github.io/proptest-book/print.html
- Teste de propriedade na prática, ICSE 2024: https://doi.org/10.1145/3597503.3639581
- *How to Specify It!*, John Hughes: https://research.chalmers.se/publication/517894/file/517894_Fulltext.pdf
- Fuzzing com estrutura: https://rust-fuzz.github.io/book/cargo-fuzz/structure-aware-fuzzing.html
- Fuzzing no CI: https://rust-fuzz.github.io/book/cargo-fuzz/ci.html
