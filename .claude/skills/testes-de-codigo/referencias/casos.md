# Escolher os casos e saber a resposta certa

Escolher entradas ao acaso repete a mesma pergunta. Estas técnicas acham as perguntas que faltam.

## Partição e limite

**Partição:** separe as entradas em grupos que o código deveria tratar do mesmo jeito, incluindo os inválidos. Um caso por grupo basta. [oficial, ISTQB]

**Limite:** o erro mora na borda (`>` no lugar de `>=`). Teste o valor da borda e os vizinhos. A versão de três valores (antes, na borda, depois) é a mais segura: se alguém escreveu `x == 10` no lugar de `x <= 10`, testar só 10 e 11 não vê, e o 9 vê. [oficial, ISTQB]

```rust
#[derive(Debug, PartialEq)]
enum Nome { Ok, Curto, Longo }

/// De 2 a 32 letras, contando letras e não bytes.
fn confere_nome(nome: &str) -> Nome {
    match nome.trim().chars().count() {
        0..=1 => Nome::Curto,
        2..=32 => Nome::Ok,
        _ => Nome::Longo,
    }
}

// Cada linha é uma pergunta diferente. A primeira coluna diz qual.
let casos = [
    ("vazio", String::new(), Nome::Curto),
    ("só espaço", "   ".into(), Nome::Curto),
    ("abaixo do mínimo", "a".into(), Nome::Curto),
    ("no mínimo", "ab".into(), Nome::Ok),
    ("acento é uma letra", "éã".into(), Nome::Ok),
    ("no máximo", "a".repeat(32), Nome::Ok),
    ("máximo com acento", "é".repeat(32), Nome::Ok),
    ("acima do máximo", "a".repeat(33), Nome::Longo),
];
for (caso, nome, esperado) in casos {
    assert_eq!(confere_nome(&nome), esperado, "{caso}");
}
```

A tabela é a exceção boa à regra de não pôr laço em teste: o laço não decide nada, e a mensagem diz qual linha falhou. Se as linhas começarem a pedir `if`, separe em testes.

## Tabela de decisão

Quando o resultado depende de várias condições juntas, monte a tabela inteira antes de escrever o teste. Ela mostra a combinação em que ninguém pensou.

| Dono | Moderador | Permissão ligada | Alvo é o dono | Pode dar timeout? |
|---|---|---|---|---|
| sim | | | não | sim |
| não | sim | sim | não | sim |
| não | sim | não | não | não |
| não | sim | sim | sim | não |
| não | não | | | não |

Cada linha é um teste. Célula vazia quer dizer "tanto faz", e isso também é uma decisão: escreva-a. Com muitas condições, o número de combinações explode. Teste então todos os **pares** de valores, e as combinações triplas só onde o risco pede.

## Estados e transições

Para conexão, chamada, sessão e tela, desenhe os estados e as setas. Depois teste:

1. **cada transição válida** (o critério mais usado); [oficial, ISTQB]
2. **as inválidas, uma por teste**: atender uma chamada que já caiu, sair duas vezes, responder depois do prazo; [oficial, ISTQB]
3. **a volta**: cair e reconectar deixa tudo como antes?
4. **o evento atrasado**: chega a resposta da tentativa anterior. Ela deve ser ignorada?

Se o estado é um `enum` com os dados dentro da variante, metade das transições inválidas nem compila. É o teste mais barato que existe.

## Lista de perguntas que acham defeito

| Tipo | Pergunte |
|---|---|
| Número | 0, 1, -1, máximo do tipo, máximo + 1, `NaN`, infinito |
| Texto | vazio, só espaço, acento, emoji, muito longo, quebra de linha, aspas e `<` |
| Lista | vazia, um item, muitos, repetidos, fora de ordem |
| Tempo | no instante exato do prazo, relógio que volta, virada do dia, fuso, horário de verão |
| Rede | não responde, responde tarde, responde duas vezes, fora de ordem, cortado no meio |
| Disco | não existe, sem permissão, cheio, arquivo pela metade |
| Concorrência | dois ao mesmo tempo, cancelado no meio, desligado durante o trabalho |
| Permissão | sem sessão, sessão vencida, de outra pessoa, de outro servidor, cargo perdido há um segundo |
| Repetição | a mesma operação duas vezes dá o mesmo resultado? |

## Testar o erro

Os defeitos catastróficos moram no tratamento de erro ([fundamentos.md](fundamentos.md)). Para cada `Result` que vem de fora:

- **Provoque a falha.** Dublê que devolve erro, porta fechada, arquivo apagado.
- **Confira o que sobrou.** O dado ficou pela metade? A pessoa foi avisada? O recurso foi solto?
- **Confira o tipo do erro**, não o texto inteiro. O texto só entra no teste quando a pessoa o lê.
- **Confira que não vazou:** a mensagem para fora não traz senha, token, SQL nem caminho interno.

```rust
#[derive(Debug, PartialEq)]
enum ErroPorta { Vazia, NaoENumero, ForaDaFaixa }

fn porta(texto: &str) -> Result<u16, ErroPorta> {
    let texto = texto.trim();
    if texto.is_empty() { return Err(ErroPorta::Vazia); }
    let n: u32 = texto.parse().map_err(|_| ErroPorta::NaoENumero)?;
    u16::try_from(n).ok().filter(|p| *p > 0).ok_or(ErroPorta::ForaDaFaixa)
}

assert_eq!(porta(" 7880 "), Ok(7880));
assert_eq!(porta("65535"), Ok(65_535));
assert_eq!(porta("65536"), Err(ErroPorta::ForaDaFaixa));
assert_eq!(porta("0"), Err(ErroPorta::ForaDaFaixa));
assert_eq!(porta(""), Err(ErroPorta::Vazia));
assert_eq!(porta("-1"), Err(ErroPorta::NaoENumero));
```

## O oráculo: de onde vem a resposta certa

Teste sem resposta confiável é só execução. Em ordem de preferência:

1. **A regra escrita:** spec, issue, contrato, RFC.
2. **Exemplo feito à mão,** pequeno o bastante para conferir no papel.
3. **Uma propriedade** que vale sempre: ida e volta, ordem, soma que não muda. Veja [propriedades.md](propriedades.md).
4. **Outra implementação:** a versão lenta e óbvia, a biblioteca de referência, o decodificador do outro lado.
5. **Relação entre duas execuções** (metamórfico): dobrar o volume dobra a amplitude; mais perda nunca melhora a nota.
6. **A saída de ontem** (snapshot ou caracterização): diz que mudou, não que está certo. Uma pessoa lê a diferença antes de aceitar.

**Não repita a conta do código no teste.** Se a função faz `preco * 0.9`, o teste diz `90`, e não `100.0 * 0.9`: senão os dois erram juntos.

Número com vírgula: compare com tolerância escolhida pelo problema, e escreva de onde ela veio. Áudio e vídeo: compare uma medida (energia, atraso, diferença média por ponto), não byte a byte, a não ser que o formato seja exato.

## Fontes

- Syllabus do ISTQB, seções 4.2 e 4.3: https://www.istqb.org/wp-content/uploads/2024/11/ISTQB_CTFL_Syllabus_v4.0.1.pdf
- Falhas catastróficas e tratamento de erro: https://www.eecg.utoronto.ca/~stumm/Papers/Yuan-OSDI-14.pdf
- Caracterização: https://www.infoq.com/news/2007/03/characterization-testing
- Livros: Myers, Aniche, Ammann e Offutt, em [bibliografia.md](bibliografia.md)
