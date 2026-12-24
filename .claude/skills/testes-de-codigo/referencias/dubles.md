# Dublês: quando trocar a parte de verdade

## Os cinco tipos

Nomes de Gerard Meszaros, explicados por Martin Fowler. [artigo]

| Tipo | O que faz | Uso típico |
|---|---|---|
| *Dummy* | Preenche o parâmetro, ninguém usa | Raro em Rust |
| *Stub* | Devolve respostas prontas | Forçar um erro ou um valor |
| *Spy* | Stub que anota como foi chamado | "O aviso saiu?" |
| *Mock* | Já vem com as chamadas que espera, e falha se forem outras | Quase nunca precisamos |
| *Fake* | Funciona de verdade, com um atalho | Servidor de mentira, rede simulada |

## Qual escolher

Pergunte nesta ordem e pare no primeiro sim:

1. **A parte real é rápida, previsível e fácil de montar?** Use a real. [livro]
2. **É nossa e só nós a acessamos** (o banco do Call)? Use a real, em teste de integração. Ela é detalhe interno: o que importa é o que fica gravado. [artigo]
3. **Outros sistemas enxergam a conversa** (e-mail, o Nexus visto pelo Call, uma API paga)? Troque por dublê e confira o que foi mandado: ali a mensagem **é** o resultado. [artigo]
4. **É lenta, instável ou difícil de provocar** (rede ruim, placa de vídeo, relógio)? *Fake*.
5. **Só preciso de um erro raro?** *Stub*, naquele teste.

**Nunca faça dublê de uma função nossa só para "isolar".** O teste passa a repetir a implementação, quebra a cada refatoração e segue verde quando as duas partes discordam.

## Dublê sem biblioteca

Em Rust, um `trait` pequeno e uma `struct` no teste bastam quase sempre:

```rust
use std::cell::RefCell;

trait Correio { fn manda(&self, para: &str, texto: &str) -> Result<(), String>; }

fn convida(correio: &dyn Correio, email: &str) -> &'static str {
    match correio.manda(email, "Você foi convidado") {
        Ok(()) => "convite enviado",
        Err(_) => "não consegui enviar, tente de novo",
    }
}

/// Anota o que mandaram e, se pedirem, recusa.
#[derive(Default)]
struct CorreioDeMentira { mandados: RefCell<Vec<String>>, fora_do_ar: bool }

impl Correio for CorreioDeMentira {
    fn manda(&self, para: &str, _texto: &str) -> Result<(), String> {
        if self.fora_do_ar { return Err("fora do ar".into()); }
        self.mandados.borrow_mut().push(para.into());
        Ok(())
    }
}

let correio = CorreioDeMentira::default();
assert_eq!(convida(&correio, "a@exemplo.com"), "convite enviado");
assert_eq!(*correio.mandados.borrow(), ["a@exemplo.com"]);

let caiu = CorreioDeMentira { fora_do_ar: true, ..Default::default() };
assert_eq!(convida(&caiu, "a@exemplo.com"), "não consegui enviar, tente de novo");
```

- O `trait` fica do nosso lado e tem **só o que usamos**. Assim, trocar de fornecedor não mexe nos testes.
- **Faça dublê do que é seu.** Não imite a biblioteca dos outros: embrulhe-a e imite o embrulho. O embrulho ganha um teste de integração com a coisa real. [livro, Freeman e Pryce]
- Confira **o que importa** da chamada. Conferir todos os campos e a ordem exata faz o teste quebrar por nada.
- Consulta não se confere ("chamou `busca` uma vez?"). Ação, sim ("mandou o e-mail").

## O dublê mente se ninguém conferir

O risco do dublê é ficar diferente do original sem ninguém notar. Defesas:

1. **Teste de contrato:** a mesma bateria roda contra o de mentira e contra o de verdade. O Nexus faz isso com a biblioteca WebRTC: `crates/nexus-transporte/tests/contrato.rs` recebe a fábrica de conexões e roda tudo para cada adaptador. [nosso]
2. **Tipos compartilhados:** o Call usa o `crates/proto` nos dois lados. Campo renomeado nem compila. [nosso]
3. **Um teste maior**, com a parte real, do caminho principal.

```rust
trait Guarda { fn poe(&mut self, k: &str, v: &str); fn le(&self, k: &str) -> Option<String>; }

/// O contrato. Toda implementação passa por aqui, a de verdade e a de mentira.
fn contrato(nova: impl Fn() -> Box<dyn Guarda>) {
    let mut g = nova();
    assert_eq!(g.le("a"), None, "o que não existe é None, não vazio");
    g.poe("a", "1");
    g.poe("a", "2");
    assert_eq!(g.le("a").as_deref(), Some("2"), "gravar de novo troca o valor");
}

#[derive(Default)]
struct NaMemoria(std::collections::HashMap<String, String>);
impl Guarda for NaMemoria {
    fn poe(&mut self, k: &str, v: &str) { self.0.insert(k.into(), v.into()); }
    fn le(&self, k: &str) -> Option<String> { self.0.get(k).cloned() }
}

contrato(|| Box::new(NaMemoria::default()));
// contrato(|| Box::new(NoDisco::em(pasta_temporaria()))); // a de verdade, no teste de integração
```

## Relógio, sorteio e ambiente

São dependências escondidas. Receba por parâmetro: `agora: DateTime<Utc>`, a semente, o caminho da pasta. Um parâmetro simples ganha de um `trait Relogio` enquanto a função só precisa saber que horas são. Veja [instaveis.md](instaveis.md).

## Fontes

- Tipos de dublê: https://martinfowler.com/bliki/TestDouble.html
- *Mocks Aren't Stubs*: https://martinfowler.com/articles/mocksArentStubs.html
- *Software Engineering at Google*, capítulo 13: https://abseil.io/resources/swe-book/html/ch13.html
- Quando usar mock, Khorikov: https://enterprisecraftsmanship.com/posts/when-to-mock/
- Livros: Freeman e Pryce, Meszaros, em [bibliografia.md](bibliografia.md)
