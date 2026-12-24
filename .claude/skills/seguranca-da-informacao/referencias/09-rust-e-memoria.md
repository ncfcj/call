# 09. Rust e segurança de memória

## O que o Rust resolve, e o que não

Falhas de memória (estouro, uso após liberar) são o que mais dá controle total ao atacante. No Android, elas caíram para menos de
20% do total em 2025, com densidade no código Rust mais de **mil vezes menor** que a histórica do C e C++. [estudo: E4]

| Rust seguro impede | Rust **não** impede |
|---|---|
| Ler ou escrever fora do limite | Permissão esquecida |
| Uso após liberar, liberar duas vezes | Injeção de SQL, comando, caminho |
| Corrida de dados | Corrida de **lógica** (conferir e depois agir) |
| Ponteiro nulo | Pânico que derruba, travamento, memória sem fim |
| Memória não iniciada | Segredo no log, criptografia mal usada |
| | O que está em `unsafe`, em C e nas dependências |

O primeiro quase-incidente em Rust do Android foi num trecho `unsafe`, e o que segurou foi outra camada, o alocador reforçado.
[estudo: E4]

## Pânico é negação de serviço

Um pacote que causa pânico derruba a tarefa. Dentro de trava, envenena o `Mutex` e derruba as próximas também. Numa thread única
de mídia, cai a sala toda.

- Em dado de fora: sem `unwrap`, `expect`, `v[i]`, `&s[a..b]`, divisão, `RefCell::borrow_mut` duvidoso.
- `get(i)`, `split_at_checked`, `chunks_exact`, `strip_prefix`, `?`.
- Fatiar `&str` por byte entra em pânico no meio de um caractere. `"é"[..1]` cai.
- `slice::copy_from_slice` exige tamanhos iguais.
- Recursão sobre dado de fora estoura a pilha, e isso **aborta** o processo, sem `catch_unwind`. Limite a profundidade.
- `catch_unwind` na borda é último recurso, para decodificador de terceiro.

Lints que ajudam: `clippy::unwrap_used`, `indexing_slicing`, `arithmetic_side_effects`. Ligue no módulo que interpreta dado de
fora; no projeto todo viram ruído.

## Inteiros

Em `debug` o estouro causa pânico; em `release`, **dá a volta em silêncio**, salvo `overflow-checks = true`.

```rust
let total = quantidade.checked_mul(tamanho).ok_or(Erro::GrandeDemais)?;
let n = u32::try_from(valor)?; // nunca `valor as u32`
```

Foi um `as` que truncava que abriu o contrabando de comando no `sqlx`. [incidente: R1]

## Memória por pedido

- `Vec::with_capacity(tamanho_que_veio_na_mensagem)` entrega a memória ao atacante. Limite antes.
- `read_to_end` sem `take(limite)`.
- `unbounded_channel` com produtor de fora: fila sem teto. Use canal limitado e decida o que fazer cheio.
- Mapa por IP, sessão ou sala que só cresce: limpe por prazo e ponha teto.
- `HashMap` padrão resiste a colisão de propósito (SipHash com semente). Trocar por um hash rápido em chave **escolhida por
  estranho** tira essa proteção.

## `unsafe` e FFI

Regras da ANSSI, a agência francesa, resumidas: [norma: N17]

- `unsafe` só para FFI ou ganho medido, no menor bloco, com `// SAFETY:` dizendo por que vale.
- Um módulo pequeno embrulha tudo e oferece interface segura.
- Do C para o Rust: confira ponteiro nulo, alinhamento, tamanho e **valor**. `bool` 2 ou `enum` fora da lista é comportamento
  indefinido. Receba inteiro e converta.
- Pânico não atravessa a fronteira: embrulhe em `catch_unwind`.
- Quem aloca libera.
- `Drop` pode não rodar (`mem::forget`, ciclo de `Rc`, aborto). Não dependa dele para segurança, como apagar chave ou soltar
  tecla: tenha outro caminho.
- `#![forbid(unsafe_code)]` nos crates que não precisam, `deny` no resto.

Codec em C (OpenH264, libvpx, FFmpeg) recebe vídeo de estranhos: é a parte mais exposta de um app de chamada. Mantenha em dia,
aceite só os perfis usados, confira tamanho antes, e, se der, ponha num processo sem poderes.

## Segredo na memória

`zeroize` e `secrecy` reduzem a janela em despejo de memória e troca em disco. Não protegem de quem lê o processo vivo. Vale para
chave de longa vida; em token de 15 minutos, não compensa.

## Fuzzing

Joga entradas aleatórias guiadas por cobertura. É o que mais acha pânico, laço e estouro em interpretador.

```rust
#![no_main]
libfuzzer_sys::fuzz_target!(|dados: &[u8]| {
    if let Some(m) = Mensagem::de_bytes(dados) {
        assert_eq!(Mensagem::de_bytes(&m.para_bytes()), Some(m)); // ida e volta
    }
});
```

- Alvo: tudo que lê bytes da rede ou de arquivo. Comece pelo protocolo próprio.
- `cargo +nightly fuzz run mensagem -- -max_total_time=60` num PR; horas, por agenda.
- Cada falha vira teste comum, com a entrada guardada.
- Sem nightly, `proptest` cobre boa parte. Veja a `testes-de-codigo`.
- **Miri** acha comportamento indefinido em `unsafe` puro (não roda FFI nem Windows).

## Falhas reais em crates que usamos

| Aviso | O quê | Lição |
|---|---|---|
| RUSTSEC-2023-0065, `tungstenite` até 0.20.0 | Cabeçalho enorme na abertura gastava minutos de CPU [R2] | Limite até na negociação |
| RUSTSEC-2024-0363, `sqlx` até 0.8.0 | Valor acima de 4 GiB vira comando [R1] | Conversão conferida, corpo limitado |
| CVE-2024-24576, `std` | Argumento de `.bat` no Windows [R3] | O sistema também interpreta |
| CVE-2026-33056, `tar` no Cargo | Pacote mudava permissão de pasta [R4] | Extrair é interpretar |
| CVE-2026-5222, Cargo | Token de um registro privado ia para outro de endereço quase igual, com `.git` no fim [R5] | Normalizar endereço é decisão de segurança |

## Conferência rápida de um PR

- [ ] `unsafe` novo: há `// SAFETY:` e motivo?
- [ ] `as` entre inteiros, `[]` em dado de fora, `unwrap` fora de teste?
- [ ] Coleção ou canal que cresce por pedido de fora?
- [ ] `format!` indo para SQL, comando, caminho ou HTML?
- [ ] `#[derive(Debug, Serialize)]` em tipo com segredo?
- [ ] Trava segurada durante `.await`?

Fontes: E4, N17, R1 a R5. Desempenho e estilo: `rust-performatico`.
