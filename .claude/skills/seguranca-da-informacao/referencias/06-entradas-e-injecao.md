# 06. Entradas e injeção

Injeção é sempre o mesmo erro: **dado e instrução no mesmo texto**. A defesa também é a mesma: mandar os dois separados.

## Validar

1. Limite o tamanho **antes** de ler.
2. Decodifique uma vez só (URL, UTF-8, JSON).
3. Normalize, se for comparar.
4. Confira contra o que é **permitido**, não contra uma lista de proibidos.
5. Devolva um tipo: `NomeDeUsuario`, e não `String`. [livro: L3]

Validação reduz a superfície; não substitui parâmetro nem escape. O sobrenome *D'Ávila* é válido e quebra SQL montado à mão.

**Unicode.** Em identificador (login, `@nome`), prefira ASCII: letras gêmeas de outro alfabeto enganam gente. Em nome livre,
tire os controles, inclusive os que invertem a direção (U+202A a U+202E, U+2066 a U+2069) e os invisíveis (U+200B, U+FEFF).
Limite caracteres **e** bytes. Cuidado ao tirar U+200D: ele compõe emojis.

## SQL

- Parâmetro sempre (`$1` com `.bind`).
- Parâmetro não serve para nome de coluna ou ordem. Use uma lista fechada:

```rust
let coluna = match ordem { Ordem::Nome => "name", Ordem::Data => "created_at" };
```

- `format!` em SQL só com constante do código. Revise cada um.
- `LIKE` com texto da pessoa: escape `%` e `_`, ou ela varre a tabela.
- O papel do app no banco não é superusuário nem cria extensão.
- Parâmetro não dispensa limite de tamanho: no `sqlx` até 0.8.0, um valor acima de 4 GiB estourava o prefixo de tamanho e o
  resto era lido como comando. [incidente: R1]

## Comando do sistema

- Prefira a biblioteca ao programa externo.
- `Command::new("ffmpeg").arg(x)`, nunca `sh -c` com texto montado.
- Argumento que começa com `-` vira opção: use `--` ou prefixe com `./`.
- **No Windows, `.bat` e `.cmd` passam pelo `cmd.exe`**, com outra regra de aspas. O Rust corrigiu o escape na 1.77.2
  (CVE-2024-24576) e de novo na 1.81. [incidente: R3] Melhor não chamar arquivo de lote com dado de fora.
- Abrir link da conversa: interprete a URL, aceite só `http` e `https`, e passe o endereço já interpretado ao sistema.

## Caminho de arquivo

O melhor caminho é o que a pessoa não escolhe: **nome gerado pelo servidor**, e o original só como texto no banco.

No Rust há uma pegadinha: `Path::join` com caminho absoluto **descarta a base**. `"/dados".join("/etc/passwd")` é
`/etc/passwd`. [testado]

```rust
pub fn dentro_da_pasta(base: &Path, pedido: &str) -> Option<PathBuf> {
    let pedido = Path::new(pedido);
    let simples = pedido.components().all(|c| matches!(c, Component::Normal(_)));
    (simples && !pedido.as_os_str().is_empty()).then(|| base.join(pedido))
}
```

[testado no Linux: recusa `/etc/passwd`, `../x`, `a/../../x` e vazio] Não cobre link simbólico dentro da pasta, nem nomes
especiais do Windows (`CON`, `NUL`, `arquivo:fluxo`, ponto no fim).

Ao abrir ZIP ou TAR, valide **cada** entrada, e recuse link simbólico. O próprio Cargo caiu nisso em 2026, pelo crate `tar`.
[incidente: R4]

## SSRF: o servidor visitando o endereço de um estranho

Alvos: metadados da nuvem (`169.254.169.254`), painéis internos, o roteador, `localhost`. A Capital One perdeu os dados de
~100 milhões de pessoas por um caminho assim, em 2019. [incidente: I9]

**Primeira escolha: não buscar.** Segunda: lista fechada de destinos. Se precisar mesmo de URL livre: [norma: G8]

1. Interprete com uma biblioteca, e use o resultado dela. Só `https`, porta 443, sem usuário na URL.
2. Resolva o nome e confira **todos** os endereços, IPv4 e IPv6.
3. **Conecte no endereço que você conferiu.** Resolver de novo na conexão permite trocar o DNS no meio (*rebinding*). No
   `reqwest`, `ClientBuilder::resolve` ou um resolvedor próprio.
4. Sem seguir redirecionamento; ou repita tudo a cada um.
5. Prazo total, tamanho máximo **depois** de descompactar, tipo esperado.
6. Regra de saída no firewall do contêiner, como segunda barreira.

```rust
pub fn publico(ip: IpAddr) -> bool {
    match ip.to_canonical() { // ::ffff:10.0.0.1 volta a ser 10.0.0.1
        IpAddr::V4(v4) => v4_publico(v4),
        IpAddr::V6(v6) => v6_publico(v6),
    }
}

fn v4_publico(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(a == 0
        || a >= 224 // multicast, reservado e broadcast
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local() // 169.254.0.0/16: metadados da nuvem
        || ip.is_documentation()
        || (a == 100 && (64..128).contains(&b)) // CGNAT
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19)))
}

fn v6_publico(ip: Ipv6Addr) -> bool {
    let [a, b, ..] = ip.segments();
    (a & 0xe000) == 0x2000 // só 2000::/3 é unicast global
        && a != 0x2002 // 6to4: esconde um IPv4
        && !(a == 0x2001 && b < 0x0200) // Teredo e outros usos especiais
        && !(a == 0x2001 && b == 0x0db8)
        && !(a == 0x3fff && b < 0x1000) // documentação
}
```

[testado com 18 endereços proibidos e 5 públicos] Some à lista o **seu próprio** IP público.

## Interpretar formatos

- **JSON com `serde`** em tipos fechados é seguro por construção: só cria os tipos que você declarou. Limite corpo e
  quantidade de itens.
- Evite formatos que criam objeto arbitrário (pickle, `BinaryFormatter`, `ObjectInputStream`, YAML com tipos).
- XML: entidades externas desligadas.
- Binário próprio: nunca reserve memória pelo tamanho **anunciado**. Confira contra o que chegou.
- Dois interpretadores que discordam são uma brecha: o proxy lê um tamanho, o servidor lê outro (contrabando de pedido).
  Guarde e repasse o que você interpretou, e não o texto original.

## Envio de arquivo

[norma: G6]

- Conta e permissão antes de aceitar um byte. Limite aplicado **durante** a leitura, em fluxo.
- Lista de extensões e tipos aceitos quando o produto permite. O `Content-Type` do cliente não prova nada; a assinatura do
  arquivo ajuda e também engana.
- Nome gerado; guardado fora da pasta servida.
- **Entregar:** `Content-Disposition: attachment`, `X-Content-Type-Options: nosniff`, `Content-Security-Policy: sandbox`, e
  de preferência outro domínio.
- Quem baixa também é conferido, a cada download.
- No Windows, marque o arquivo salvo como vindo da internet (*Mark of the Web*), para o SmartScreen agir.
- Antivírus ajuda contra o conhecido; não é a barreira principal.

**Imagem é programa para o decodificador.** Um PNG de 12.000 × 12.000 com 710 KB ocupa 144 MB em tons de cinza, e 576 MB em
RGBA. [testado e conta]

```rust
let mut leitor = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
let mut limites = image::Limits::default();
limites.max_image_width = Some(8192);
limites.max_image_height = Some(8192);
limites.max_alloc = Some(128 * 1024 * 1024);
leitor.limits(limites);
let imagem = leitor.decode()?;
```

[testado com `image` 0.25: recusa o PNG acima] Some: poucas decodificações ao mesmo tempo, só os formatos necessários
(`default-features = false`), e regravar a imagem, o que apaga localização e truques.

O **cliente** também decodifica o que os outros mandam. Os mesmos limites valem lá.

Fontes: G6, G8, L3, R1, R3, R4, I9. Envio retomável e integridade: `transmissao-multimidia`, 06.
