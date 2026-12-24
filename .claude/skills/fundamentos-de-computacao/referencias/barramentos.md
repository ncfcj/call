# Barramentos: como as peças conversam

Sumário: 1. O mapa · 2. PCI Express · 3. Como a CPU e o dispositivo se falam · 4. DMA, passo a passo ·
5. Interrupção ou consulta · 6. IOMMU · 7. Outros caminhos · 8. O caminho de um dado · 9. Regras práticas

## 1. O mapa

"Barramento" vem do tempo em que todos dividiam os mesmos fios. Hoje são quase todos **ligações ponto a
ponto**, com pacotes, como uma rede pequena. Num desktop típico:

```
            RAM (2 canais)
                 |
   +-------- CPU (núcleos, L3, controlador de memória, vídeo integrado) --------+
   |  PCIe x16                    |  PCIe x4                    |  DMI (chipset) |
 placa de vídeo                SSD principal                  chipset
 (com RAM própria)                                    outros SSDs, USB, SATA, rede, som
```

O que tirar do desenho:

- **A RAM é o ponto de encontro.** SSD, rede e som entregam na RAM; a CPU lê de lá.
- **Tudo atrás do chipset divide uma ligação só.** No i9-12900K é o DMI 4.0 x8 [12900k], uns 15,8 GB/s por
  sentido [conta]. Dois SSDs rápidos e uma rede de 10 Gb no chipset disputam esse cano.
- **As vias são poucas.** O mesmo processador tem 20 vias PCIe, em x16+x4 ou x8+x8+x4 [12900k]. Em muitas
  placas-mãe, ocupar um encaixe de SSD tira vias da placa de vídeo. Confira o manual e o GPU-Z.

## 2. PCI Express

- **Vias** (x1, x4, x8, x16) são pares de fios independentes nos dois sentidos ao mesmo tempo.
- **Geração** define a velocidade da via e dobra a cada passo. A ligação roda no menor dos dois lados.

| Geração | GT/s por via | Codificação | GB/s por via, por sentido | x4 | x16 |
|---|---|---|---|---|---|
| 3.0 | 8 | 128b/130b | 0,98 | 3,9 | 15,8 |
| 4.0 | 16 | 128b/130b | 1,97 | 7,9 | 31,5 |
| 5.0 | 32 | 128b/130b | 3,94 | 15,8 | 63,0 |
| 6.0 | 64 | PAM4, blocos fixos com correção de erro | 7,4 | 29,5 | 118 |
| 7.0 | 128 | PAM4, igual à 6.0 | o dobro da 6.0 | | |

Fontes: taxa e codificação em [pcie] e [pcie7]. As colunas de 3.0 a 5.0 são [conta]: GT/s × 128/130 ÷ 8. A
de 6.0 já desconta o custo dos blocos, com 92,2% de eficiência [pcie6].

- Ainda há **cabeçalho em cada pacote**, de 20 a 24 bytes. Com carga de 256 bytes o custo é baixo; com
  64 bytes, perto de um quarto da banda. [pcie-bench]
- **A viagem tem um custo fixo alto, quase igual para 1 ou 64 bytes.** Depois soma o tempo no fio: 4 KB levam uns 520 ns num
  PCIe 3.0 x8 e 130 num 4.0 x16. [conta] Ler 64 bytes levou 547 ns na mediana num Xeon E5 e 1.213
  ns num Xeon E3; em pacotes pequenos de rede, o PCIe era mais de 90% do atraso medido na placa.
  [pcie-bench] São medidas de 2018: use a ordem de grandeza.
- **Escrita é mais barata que leitura.** A escrita sai e a CPU segue; a leitura espera a volta. Um bom
  projeto faz cada lado **escrever** no lado do outro e ler só da própria memória.

## 3. Como a CPU e o dispositivo se falam

| Meio | Quem move | Bom para |
|---|---|---|
| Registradores mapeados em memória (MMIO) | CPU, poucos bytes | Dar ordem: "tem trabalho novo" |
| DMA | O dispositivo, sozinho | Dado de verdade |
| Interrupção | O dispositivo avisa a CPU | "Terminei" |

Quase todo dispositivo rápido (SSD NVMe, placa de rede, GPU, USB 3) usa a mesma receita: um **anel de
pedidos** e um **anel de respostas** na RAM. A CPU escreve vários pedidos, toca a "campainha" (um registro
MMIO) uma vez, e o dispositivo busca, executa e escreve as respostas. É o mesmo desenho do `io_uring` e das
filas de comando da GPU. Reconhecer o padrão ajuda: **agrupar pedidos por campainha** é sempre a alavanca.

## 4. DMA, passo a passo

Ler um bloco do disco ou receber um pacote:

1. O driver escolhe um buffer na RAM e **prende** as páginas, para o sistema não as tirar de lá.
2. Traduz o endereço para o que o dispositivo enxerga e escreve o pedido no anel.
3. Toca a campainha.
4. O dispositivo escreve direto na RAM, sem a CPU. No x86, o hardware mantém o cache de acordo. Em muitos
   ARM pequenos, o driver precisa limpar o cache à mão. [dma]
5. O dispositivo grava a resposta e interrompe.
6. O driver acorda quem esperava. Se o buffer era do sistema, há **uma cópia** até o do programa.

Consequências:

- Durante o DMA, **o buffer não é seu**. Ler, escrever ou soltar antes do aviso corrompe dados.
- "Sem cópia" (zero copy) quer dizer tirar o passo da cópia. Custa prender páginas e controlar quem é dono;
  para blocos pequenos, copiar é mais barato que administrar.
- Memória presa não pode ir para o disco. Demais dela sufoca o resto do sistema.

## 5. Interrupção ou consulta

- **Interrupção** acorda a CPU: ótimo quando o evento é raro, ruim com um milhão por segundo.
- **Consulta contínua** (polling) tem o menor atraso e queima um núcleo.
- **Na prática, misto:** interrompe na primeira, consulta enquanto houver trabalho, volta a dormir. Placas
  também **juntam** várias respostas numa interrupção, o que troca atraso por CPU.
- As interrupções modernas (MSI-X) são escritas na memória, podem ser até 2.048 por dispositivo e ir para
  núcleos diferentes. Uma vantagem: o aviso **não ultrapassa o dado** que veio antes dele. [msi]

## 6. IOMMU

É a memória virtual dos dispositivos: traduz o endereço que eles usam e bloqueia o que não é deles. Protege
contra dispositivo com defeito ou malicioso, e é o que permite entregar uma placa a uma máquina virtual.
Tem um cache de traduções próprio. Quando o conjunto de buffers não cabe nele, leituras pequenas perdem muito:
**quase 70% de vazão em 64 bytes, 30% em 256** e nada perceptível a partir de 512, num Xeon em que o limite apareceu com 256 KB
de buffers. [pcie-bench] Solução: poucos buffers, grandes e reaproveitados, e páginas grandes.

## 7. Outros caminhos

- **USB:** a máquina pergunta, o dispositivo responde, num ritmo. Uma webcam 1080p60 em NV12 são 187 MB/s
  [conta], bem acima do que o USB 2.0 carrega (480 Mb/s, 60 MB/s brutos). Por isso ela manda MJPEG ou H.264
  nesse caso, e descomprimir custa CPU. Aparelhos no mesmo hub dividem a banda.
- **SATA:** 6 Gb/s brutos, perto de 550 MB/s úteis. NVMe não é um "SSD melhor": é o SSD ligado direto no PCIe,
  com muitas filas no lugar de uma.
- **Rede:** 1 Gb/s são 125 MB/s; 10 Gb/s, 1,25 GB/s. Cabe folgado numa via PCIe 4.0.
- **Áudio:** pouca banda e prazo rígido. 48 kHz estéreo de 16 bits são 192 KB/s; o problema é entregar o bloco
  a cada poucos milissegundos sem falhar.
- **Memória unificada** (vídeo integrado, celular, Apple): CPU e GPU dividem a mesma RAM. Some a viagem pelo
  PCIe, mas a banda é uma só e a coerência ainda pode exigir limpeza de cache.
- **Máquina virtual e WSL2:** disco e rede passam por dispositivos virtuais, com cópias e trocas extras. Meça
  dentro dela, não suponha o número do hardware.

Unidades: **b** é bit, **B** é byte. GB são 10⁹ bytes; GiB, 2³⁰, 7% a mais. Disco e rede anunciam em decimal.

## 8. O caminho de um dado

Desenhe assim antes de decidir. Exemplo, compartilhar uma tela:

| | Caminho pela RAM | Caminho pela placa |
|---|---|---|
| Capturar | Textura na placa | Textura na placa |
| Trazer para a RAM | PCIe, e espera pela GPU | não há |
| Converter RGBA em NV12 | CPU, lê 33 MB e escreve 12 MB | Placa, na própria memória |
| Codificar | CPU, ou sobe de novo pelo PCIe | Codificador dedicado da placa |
| Resultado | Alguns KB na RAM | Alguns KB na RAM |

O caminho da direita só atravessa o PCIe **depois de comprimido**: a 20 Mb/s e 60 quadros, uns 42 KB por
quadro no lugar de 12 a 33 MB, de 300 a 800 vezes menos [conta]. O princípio serve para tudo:
**reduza o dado onde ele nasce e só então o mova.** Vale para banco (filtrar na consulta), rede (comprimir
antes), disco (ler só a coluna usada).

## 9. Regras práticas

- Conte travessias: quantas vezes o dado cruza a RAM e o PCIe? Cada uma precisa de motivo.
- Poucas transferências grandes no lugar de muitas pequenas.
- Compare o que você tem com o teto. Usando 2% da banda, o problema é espera, não largura.
- Confira a ligação de verdade. Placa em x4 por causa de um encaixe errado acontece, e no repouso a
  geração cai para economizar energia: olhe com carga.
- Desconfie de "GB/s" sem dizer se é por sentido, bruto ou útil.
