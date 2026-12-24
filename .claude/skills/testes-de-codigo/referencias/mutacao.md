# Testes de mutação

A ferramenta estraga o código de propósito, uma mudança por vez (troca `==` por `!=`, devolve `false`, apaga um `!`), e roda os testes. Se algum falha, a mutação foi **pega**. Se todos passam, **sobreviveu**: existe um comportamento que nenhum teste confere.

É a resposta para "quem testa os testes?".

## Por que confiar

A ideia supõe que programador competente erra por pouco, e que quem pega o erro simples pega boa parte dos complexos. [artigo]

- Em 357 defeitos reais, 73% correspondiam a alguma mutação comum. Para 17% não havia mutação que servisse: algoritmo errado e código que falta. [artigo]
- No Google, 70% dos defeitos graves estudados teriam aparecido como mutação sobrevivente na mudança que os criou. Com o uso, as equipes passaram a escrever mais testes, e melhores. [relato]

**Ela não acha a regra que você esqueceu de escrever.** Só mexe no código que existe.

## Cobertura contra mutação, medido

```rust
pub fn maior(a: u32, b: u32) -> bool { a > b }
pub fn menor(a: u32, b: u32) -> bool { a < b }
pub fn ate(a: u32, b: u32) -> bool { a <= b }

/// Cobra o frete, grátis acima de 100.
pub fn total(compra: u32) -> u32 {
    let frete = if compra > 100 { 0 } else { 15 };
    compra + frete
}

// O teste fraco: passa por tudo e quase não confere.
maior(1, 2); menor(1, 2); ate(1, 2);
assert_eq!(total(200), 200);
assert!(total(50) > 50);
```

Cobertura de linha, região e função: **100%**. Mutação: **14 de 20 sobrevivem**. [medido, `cargo-llvm-cov` 0.9 e `cargo-mutants` 27.1]

## Ler o resultado do `cargo-mutants`

| Resultado | Significa | Faça |
|---|---|---|
| `caught` | Um teste falhou | Nada |
| `missed` | Ninguém percebeu | Veja abaixo |
| `unviable` | Não compilou | Nada |
| `timeout` | O teste travou, em geral por laço sem fim | Conta como falha no CI. Investigue ou pule com motivo |

Códigos de saída: 0 tudo pego, 2 algum sobreviveu, 3 algum estourou o tempo, 4 os testes já falhavam sem mutação. [oficial]

**Sobrevivente: pergunte nesta ordem**

1. **Falta conferir um comportamento?** Escreva o teste desse comportamento, pela interface pública. Não escreva um teste "para matar o mutante": ele sai preso ao detalhe.
2. **O código é inútil?** Se tirar não muda nada, tire. É o melhor desfecho.
3. **É equivalente?** Muda o texto e não o resultado (um cache que só deixa mais lento, um `>` que dá no mesmo que `>=`). Às vezes dá para reescrever de modo que a mutação deixe de existir. Senão, pule com motivo.
4. **É código que não vale testar?** Log, `Debug`, texto de diagnóstico. Pule com motivo.

Pular, do mais preciso para o mais largo:

```toml
# .cargo/mutants.toml
exclude_re = ["impl Debug"]          # pelo nome que aparece no --list
exclude_globs = ["src/gerado/**"]    # arquivos inteiros
```

No código: `#[mutants::exclude_re("with 0")]` tira só uma mutação, e `#[mutants::skip]`, a função toda. Os dois precisam do crate `mutants` como dependência comum. [oficial]

## O que ele não vê

Verde na mutação **não** quer dizer bem testado:

- **Bordas com `>=` e `<=`.** Ele troca `>` por `>=`, mas `>=` só por `<`. Nós conferimos: em `tentativas >= limite && !admin`, dois casos, `(10, 5)` e `(1, 5)`, sem admin, pegam as 5 mutações. Nenhum deles testa o limite exato nem o admin. [medido] As bordas continuam por sua conta: [casos.md](casos.md).
- **Apagar teste passa.** O `--in-diff` olha só o código do programa. Um PR que apaga um teste não gera mutação, e a saída é 0. [oficial, e medido] Olhe os testes removidos na revisão.
- **Longe da mudança.** Com `--in-diff`, mudar uma função pode deixar outra sem teste, e ele não avisa. Por isso existe a rodada completa. [oficial]
- **Só os testes do mesmo pacote.** Por padrão, uma mutação em `proto` não roda os testes do `server`. O comportamento precisa de teste no próprio crate, ou de `--test-workspace=true`, bem mais lento. [oficial]
- **Outro sistema.** Ele não entende `#[cfg(windows)]`: no Linux, essa função aparece como sobrevivente, mesmo testada no Windows. [oficial]
- **Doctest**, se rodar com o `nextest`. [oficial]
- **Teste instável** estraga o resultado: a falha por acaso conta como "pega".

## No dia a dia

```text
cargo mutants --list -p call-core                      # o que seria mudado
git diff origin/main... > /tmp/pr.diff
cargo mutants --workspace --in-diff /tmp/pr.diff       # o mesmo que o CI faz no PR
cargo mutants -f crates/core/src/voice_controls.rs     # um arquivo só
```

- **Mutação é ferramenta de revisão, não nota.** O Google mostra no máximo uma mutação por linha, só nas linhas mudadas e cobertas, e aprendeu a esconder as improdutivas (log, tempo, configuração). As úteis passaram de 15% para 89%. Ele não persegue uma nota geral. [relato]
- Barrar o PR por sobrevivente, como faz o Call, funciona porque olha **só as linhas mudadas** e aceita exceção com motivo.
- Muitas mutações: divida com `--shard k/n`, com os mesmos argumentos em todos, e use `--baseline=skip` se os testes já passaram em outro job. [oficial]
- O tempo é (compilar + testar) × mutações. Ajudam: testes rápidos no próprio crate, `-j`, ligador rápido e um perfil sem informação de depuração. [oficial]
- `--timeout` fixo evita que máquina ocupada vire falso `timeout`. Sem ele, o prazo é 5 vezes o tempo normal, com mínimo de 20 s. [oficial]

## Fontes

- `cargo-mutants`: https://mutants.rs/
- Resultados: https://mutants.rs/using-results.html
- Lista de mutações: https://mutants.rs/mutants.html
- `--in-diff`: https://mutants.rs/in-diff.html
- Pacotes: https://mutants.rs/workspaces.html
- Limitações: https://mutants.rs/limitations.html
- Mutações e defeitos reais, FSE 2014: https://homes.cs.washington.edu/%7Emernst/pubs/mutation-effectiveness-fse2014.pdf
- O efeito no Google: https://ar5iv.labs.arxiv.org/html/2103.07189
- Mutação em grande escala: https://ar5iv.labs.arxiv.org/html/2102.11378
- Levantamento da área: https://mutationtesting.uni.lu/survey.pdf
