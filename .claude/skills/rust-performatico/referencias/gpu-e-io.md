# GPU, disco e rede

## O modelo da GPU, visto do Rust

- A CPU **grava comandos** e os entrega numa fila. A GPU executa depois, em paralelo. Retornar de `submit` não quer dizer que acabou.
- Placa dedicada tem memória própria, do outro lado do PCIe. Mandar é barato perto de **trazer de volta**, porque trazer obriga a esperar a fila esvaziar.
- O verificador de empréstimos não enxerga a GPU. Escrever numa memória que ela ainda lê é corrida de dados do mesmo jeito. O `wgpu` protege disso; `windows-rs` com D3D11 e Vulkan cru, não.

Três perguntas para qualquer caminho de imagem:
1. Quantas vezes o quadro cruza entre CPU e GPU? O ideal é nenhuma ou uma.
2. Quem espera quem, e em qual thread?
3. O que é criado a cada quadro? O ideal é nada.

## `wgpu`

A própria documentação resume os erros comuns: [código: wgpu 31.0]

- **Atualize com `write_buffer` e `write_texture`**, em vez de criar um buffer mapeado por atualização.
- **Não crie buffers e texturas por quadro.** Junte os pequenos num grande.
- **Poucos `submit` por quadro**, de 1 a 5. Cada um pode levar vários `CommandBuffer`.
- **Agrupe os recursos pela frequência de troca:** por quadro no grupo 0, por passada no 1, por material no 2.

Detalhes que pegam:

- `write_buffer` copia os dados na hora para uma área de passagem nova, liberada depois do envio seguinte. A transferência só começa no próximo `submit`. [código: wgpu 31.0] Para muitos pedaços pequenos por quadro, use `StagingBelt`, que reaproveita essas áreas. Para dados gerados na hora, `write_buffer_with` evita a cópia intermediária.
- Em `copy_buffer_to_texture` e na volta, cada linha precisa ter múltiplo de 256 bytes. Em `write_texture`, não. [código: wgpu-types 31.0] Quem lê de volta tem de pular o enchimento:

```rust
/// Bytes por linha que o wgpu exige ao copiar entre textura e buffer.
fn linha_alinhada(largura: u32, bytes_por_pixel: u32) -> u32 {
    (largura * bytes_por_pixel).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

/// Tira o enchimento do fim de cada linha.
fn sem_enchimento(origem: &[u8], alinhada: usize, util: usize) -> Vec<u8> {
    origem.chunks(alinhada).flat_map(|linha| &linha[..util]).copied().collect()
}

assert_eq!(linha_alinhada(1920, 4), 7680); // 7680 já é múltiplo de 256
assert_eq!(linha_alinhada(1366, 4), 5632); // 5464 vira 5632
assert_eq!(sem_enchimento(&[1, 2, 0, 0, 3, 4, 0, 0], 4, 2), [1, 2, 3, 4]);
```

- Dados do Rust para o shader: `#[repr(C)]` mais `bytemuck::Pod`, que recusa preenchimento escondido. No WGSL, `vec3<f32>` se alinha a 16 bytes, e o Rust não sabe disso: prefira `vec4` ou preencha à mão.
- Trabalho por pixel, como converter YUV em RGB, redimensionar e misturar, é da GPU. O desenho da tela no Call já faz a conversão no shader, com três texturas fixas. [nosso]
- Compile os `pipelines` na abertura, não no primeiro uso, para não travar no meio.

## Ler de volta sem travar

Mapear logo depois de copiar faz a CPU esperar a GPU inteira. A Microsoft recomenda esperar **ao menos dois quadros**: a cópia pedida no quadro N deve estar pronta em N+2. [oficial: Microsoft, D3D10]

1. Crie um anel de 3 texturas de passagem (`STAGING`), uma vez só.
2. No quadro N, copie para a vaga `N % 3`.
3. Leia a vaga mais antiga. No D3D11, `D3D11_MAP_FLAG_DO_NOT_WAIT` devolve `DXGI_ERROR_WAS_STILL_DRAWING` no lugar de esperar: aí pule esse quadro. [oficial: Microsoft]
4. Respeite o passo da linha (`RowPitch`) que vem com o mapeamento. Ele pode ser maior que a largura.

Isso troca dois quadros de atraso por não travar. **Se o destino é o codificador da própria placa, não leia de volta:** entregue a textura direto a ele. É a diferença entre dois cruzamentos do PCIe e nenhum.

Memória mapeada para escrita **não se lê**. Ela pode ser do tipo que combina escritas, e ler dali é muito lento. Até um `*p += 1` lê. [oficial: Microsoft] Monte o valor fora e grave em sequência, com `copy_from_slice`.

## Ritmo de quadros

- A 60 Hz há 16,7 ms por quadro. A 120 Hz, 8,3 ms, para tudo: estado, layout, desenho e envio.
- O Zed passou por três problemas ao buscar 120 fps no macOS: esperar a GPU na thread principal, escrever num buffer que a GPU ainda lia e a tela baixar a frequência por falta de quadros. A solução combinou um conjunto de buffers reaproveitados (três em voo) e reapresentar a cena por 1 s depois da última interação. [relato]
- Só redesenhe quando algo mudou. Se os quadros chegam mais rápido que a tela, mostre o mais novo e jogue os outros fora.

## Disco

- `File` não tem buffer: cada `write!` pequeno é uma chamada ao sistema. Gravar 200 mil linhas curtas levou de 17 a 19 vezes mais tempo sem `BufWriter`. [medido]
- `BufWriter` tenta gravar o resto ao ser destruído, mas **engole o erro**. Chame `flush()`. [oficial] E `flush` entrega ao sistema, não ao disco: para sobreviver a uma queda de energia, `sync_all`.
- Trocar um arquivo sem risco: grave num temporário na mesma pasta, `sync_all` e depois `rename`.
- `read_line` com uma `String` reusada evita uma alocação por linha, que é o que `lines()` faz.
- `mmap` não é sempre mais rápido. No ripgrep, ele ganhou em um arquivo grande e perdeu em milhares de pequenos, pelo custo de montar cada mapa. [artigo] E outro processo pode mudar o arquivo por baixo, o que torna `mmap` uma operação `unsafe`.

```rust
use std::io::{BufWriter, Write};

fn grava(destino: impl Write, linhas: &[&str]) -> std::io::Result<()> {
    let mut saida = BufWriter::new(destino);
    for linha in linhas { writeln!(saida, "{linha}")?; }
    saida.flush() // o erro da última parte aparece aqui
}
let mut memoria = Vec::new(); // `impl Write` deixa testar sem disco
grava(&mut memoria, &["a", "b"]).unwrap();
assert_eq!(memoria, b"a\nb\n");
```

## Rede

Protocolo, congestionamento e perda ficam nas skills de rede. Do lado do Rust:

- Um `recv_from` por pacote é uma chamada ao sistema por pacote. Reuse o buffer. Quando a CPU limitar, `quinn-udp` traz envio e recebimento em lote (GSO e GRO).
- `bytes::Bytes` manda o mesmo pacote a vários destinos sem copiar o conteúdo.
- **Quem lê o socket só lê.** Decodificar, travar ou desenhar ali enche o buffer do sistema, e ele descarta.
- Separe protocolo de I/O (*sans-IO*): a lógica recebe bytes e a hora, e devolve bytes e o próximo prazo. O `str0m` é assim: sem thread interna, sem socket e com o tempo como entrada. [código: str0m 0.26] Dá para testar perda e relógio torto sem rede.
- Nunca confie no tamanho que veio no pacote:

```rust
struct Cabecalho { sequencia: u16, tamanho: u16 }

/// Lê o cabeçalho e devolve o resto. `None` se o pacote estiver curto ou mentir o tamanho.
fn le(pacote: &[u8]) -> Option<(Cabecalho, &[u8])> {
    let (inicio, resto) = pacote.split_first_chunk::<4>()?;
    let [a, b, c, d] = *inicio;
    let cabecalho = Cabecalho {
        sequencia: u16::from_be_bytes([a, b]),
        tamanho: u16::from_be_bytes([c, d]),
    };
    let corpo = resto.get(..usize::from(cabecalho.tamanho))?;
    Some((cabecalho, corpo))
}
let (c, corpo) = le(&[0, 7, 0, 2, 10, 20]).unwrap();
assert_eq!((c.sequencia, corpo), (7, &[10, 20][..]));
assert!(le(&[0, 7, 0, 9, 10]).is_none());
assert!(le(&[0]).is_none());
```

## Fontes

- `wgpu`, o que fazer e evitar: https://wgpu.rs/doc/src/wgpu/documentation/best_practices/dos_and_donts.rs.html
- `Queue`: https://docs.rs/wgpu/latest/wgpu/struct.Queue.html. `StagingBelt`: https://docs.rs/wgpu/latest/wgpu/util/struct.StagingBelt.html
- Ler recursos sem parar a GPU: https://learn.microsoft.com/en-us/windows/win32/direct3d10/d3d10-graphics-programming-guide-resources-mapping
- `Map` no D3D11: https://learn.microsoft.com/en-us/windows/win32/api/d3d11/nf-d3d11-id3d11devicecontext-map
- `DO_NOT_WAIT`: https://learn.microsoft.com/en-us/windows/win32/api/d3d11/ne-d3d11-d3d11_map_flag
- Zed a 120 fps: https://zed.dev/blog/120fps
- `BufWriter`: https://doc.rust-lang.org/std/io/struct.BufWriter.html. I/O: https://nnethercote.github.io/perf-book/io.html
- ripgrep e `mmap`: https://burntsushi.net/ripgrep/
- Sans-IO: https://sans-io.readthedocs.io
