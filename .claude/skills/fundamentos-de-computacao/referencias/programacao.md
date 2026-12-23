# Programação: complexidade, dados, números e correção

Sumário: 1. Complexidade, com constante · 2. Escolher a estrutura · 3. Números · 4. Texto · 5. Tempo e datas ·
6. Bytes e formatos · 7. O que o compilador faz · 8. Correção · 9. Erros e falhas · 10. Regras práticas

## 1. Complexidade, com constante

A notação O descreve o **crescimento**, não o tempo. Serve para prever o que acontece quando os dados dobram.

| Ordem | Dobrou a entrada | 1.000 itens | 1.000.000 de itens |
|---|---|---|---|
| O(1) | Igual | 1 | 1 |
| O(log n) | +1 passo | 10 | 20 |
| O(n) | 2 vezes | mil | 1 milhão |
| O(n log n) | Pouco mais de 2 vezes | 10 mil | 20 milhões |
| O(n²) | 4 vezes | 1 milhão | 1 trilhão |

Com uns 10⁹ passos simples por segundo, n² com mil itens leva 1 ms e passa despercebido; com um milhão, leva **17
minutos**. [conta] É por isso que o defeito aparece no cliente grande e não no teste.

- **n² escondido:** `contém` numa lista dentro de um laço, concatenar texto em laço, remover do começo de um vetor,
  uma consulta ao banco por item (n+1), redesenhar a lista inteira a cada item novo.
- **A constante decide para n pequeno.** Um passo em memória contígua custa menos de 1 ns; um passo que erra o cache, 80.
  Um vetor de 100 itens percorrido inteiro ganha de quase tudo.
- **Amortizado** quer dizer barato na média e caro de vez em quando. Um vetor que dobra copia tudo naquele momento. Em
  caminho com prazo, reserve antes.
- **Pior caso existe.** Tabela de espalhamento degrada com chaves escolhidas por um atacante: use função com semente para
  entrada de fora.

## 2. Escolher a estrutura

| Preciso de | Use | Observação |
|---|---|---|
| Percorrer, acessar por posição | Vetor | O padrão. Contíguo |
| Achar em poucos itens (até dezenas) | Vetor e busca simples | Meça antes de trocar |
| Achar em muitos que mudam pouco | Vetor ordenado e busca binária | Compacto, bom de gravar |
| Achar por chave, muda muito | Tabela de espalhamento | Sem ordem; reserve o tamanho |
| Ordem e faixas ("de tal a tal") | Árvore B | Melhor que binária: muitos itens por linha de cache |
| Sempre o menor ou maior | Heap binário | Agenda, prioridades |
| Entrar de um lado, sair do outro | Fila circular | Fixa, sem alocar |
| "Pertence?" com pouca memória | Filtro de Bloom | Diz "talvez" ou "não" |
| Prefixos | Trie ou vetor ordenado | |
| Referência que sobrevive a remoções | Vetor com índice e geração | Detecta uso de item já removido |
| Lista encadeada | Quase nunca | Cada nó é uma ida à memória |

Padrões que resolvem muito: **ordenar antes**, **pré-calcular**, **dois ponteiros**, **janela deslizante**, **dividir e
conquistar**, **guardar resultados repetidos** e **grafo** com largura ou profundidade. Reconhecer que o problema é um
grafo (dependências, permissões, rotas) costuma ser metade da solução.

**Cache de resultados** precisa das três respostas: qual a chave completa, quando invalida, e qual o limite.

## 3. Números

**Inteiros**

- Complemento de dois: `i8` vai de −128 a 127. O negativo do menor não cabe.
- **Estouro** muda conforme a linguagem: dá a volta, para o programa ou é indefinido (C com sinal). Decida de propósito:
  verificar, saturar ou dar a volta. Som e cor quase sempre querem saturar.
- Subtrair sem sinal passa do zero para um número enorme. `a - b < 0` nunca acontece.
- Contador de milissegundos em 32 bits dá a volta em **49,7 dias**. Contador de RTP e número de sequência dão a volta de
  propósito: compare pela diferença, não por `<`.
- Tamanho vindo de fora: verifique **antes** de multiplicar e de alocar.
- Média de dois índices: `a + (b - a) / 2` não estoura se `0 ≤ a ≤ b`. No caso geral, use um tipo maior ou a função pronta (`midpoint`
  no Rust e no C++).

**Ponto flutuante** [goldberg]

- É notação científica em base 2. `0,1` não tem forma exata, então `0,1 + 0,2 ≠ 0,3`.
- `f32` tem uns 7 algarismos; `f64`, uns 15 a 16. Inteiros são exatos até 2²⁴ (16,7 milhões) e 2⁵³.
- **A ordem muda o resultado.** (a + b) + c pode ser diferente de a + (b + c). Paralelizar uma soma muda os últimos
  algarismos.
- **Cancelamento:** subtrair números próximos apaga algarismos bons. Reescreva: `(x − y)(x + y)` no lugar de `x² − y²`.
- Compare com tolerância **adequada à grandeza**. NaN é diferente de tudo, até dele mesmo, e contamina a conta.
- **Tempo em segundos num `f32` se degrada:** depois de 36 horas e meia, o menor passo é 1/64 s, quase um quadro. [conta]
  Guarde tempo em inteiro.
- **Dinheiro nunca em ponto flutuante.** Inteiro em centavos, ou decimal.

**Sinais:** amostrar a menos que o dobro da maior frequência cria frequência falsa. Por isso se filtra **antes** de
reduzir som ou imagem. Decibel é logaritmo: +6 dB dobra a amplitude; a percepção de volume também é, então controle
linear parece errado.

**Sorteio:** gerador comum para simulação, com semente registrada. **Gerador do sistema** para senha, token e chave.

## 4. Texto

- Unicode dá um número a cada caractere; **UTF-8** grava de 1 a 4 bytes. Tamanho em bytes, em pontos de código e em letras
  visíveis são três números diferentes: "é" pode ser um ponto ou dois, e um emoji de família são vários.
- Não corte por byte. Limite de tamanho: diga de qual dos três se fala, dos dois lados do sistema.
- **Normalize** (NFC) antes de comparar. Para nome de usuário, trate também letras parecidas de outros alfabetos.
- Maiúsculas dependem do idioma: o "i" turco. Não use para lógica.
- Caminho de arquivo pode não ser texto válido. Windows usa UTF-16 por baixo.

## 5. Tempo e datas

- Guarde em UTC, mostre no fuso da pessoa. Evento **futuro** marcado por pessoa: guarde a hora local e o nome do fuso,
  porque a regra pode mudar.
- Um dia pode ter 23 ou 25 horas. Some dias com calendário, não com 86.400 s.
- Duração é com relógio monotônico (concorrencia.md).

## 6. Bytes e formatos

- **Ordem dos bytes:** x86 e ARM usam o menos significativo primeiro; protocolos de rede, o contrário. Declare sempre.
- Não grave a memória da struct direto: buracos, ordem e tamanho mudam entre versões e máquinas.
- **Todo formato gravado ou transmitido nasce com versão**, e com regra para campo desconhecido. O novo precisa ler o
  velho, e o velho não pode quebrar com o novo.
- JSON para interface e depuração; binário (Protobuf, postcard) quando volume ou custo pesa. Meça antes: rede e banco
  costumam pesar mais.
- Entrada de fora: limite de tamanho e profundidade **antes** de interpretar.
- **Soma de verificação** acha erro, não ataque. Para ataque, código autenticado. Senha usa função lenta (Argon2), nunca
  SHA puro. Criptografia vem de biblioteca, nunca feita em casa.

## 7. O que o compilador faz

- Embute funções, tira contas de dentro do laço, apaga o que ninguém usa, vetoriza, troca desvio por conta.
- Só faz o que **prova** ser seguro. O que atrapalha: dois ponteiros que podem apontar para o mesmo lugar, chamada opaca,
  verificação de limite no meio do laço, ponto flutuante.
- **Comportamento indefinido** é uma promessa sua que ele usa para otimizar. Quebrada, o defeito aparece longe da causa.
- Abstração resolvida na compilação (genérico) sai de graça na execução e custa tamanho e tempo de compilação. Chamada
  virtual custa pouco por si; perde-se o que seria embutido.
- Binário maior ocupa mais cache de instruções. Mais embutido não é sempre mais rápido.

## 8. Correção

- **Invariante:** o que é sempre verdade sobre o dado. Escreva, confira na entrada e deixe os tipos garantirem o resto.
  Melhor que validar em dez lugares é tornar o estado inválido impossível de montar.
- **Limites:** vazio, um, cheio, repetido, negativo, máximo, fora de ordem, duas vezes ao mesmo tempo.
- **Idempotência:** repetir não muda o resultado. Tudo que passa por rede será repetido um dia.
- **Determinismo:** com relógio, sorteio e entrada injetados, o defeito vira teste.
- Teste de exemplo mostra o caso; **teste de propriedade** procura o que você não imaginou ("gravar e ler devolve
  igual"); **fuzzing** serve para todo código que lê bytes de fora.
- Depurar é método científico: reproduza, diminua o caso, uma hipótese por vez, corte o espaço pela metade (`git
  bisect`). Corrigir sem saber a causa é mudar o sintoma de lugar.

## 9. Erros e falhas

- Separe **erro esperado** (arquivo não existe, rede caiu) de **defeito** (invariante quebrada). O primeiro se trata; o
  segundo para alto e cedo.
- Erro carrega contexto: o que tentava, com qual dado. Trate **uma vez**, onde há como decidir.
- Falha parcial é o normal em rede: a resposta que não chegou **não** diz se a operação aconteceu.
- Nova tentativa só em operação idempotente, com espera que cresce, sorteio e teto.
- Todo recurso tem limite: memória, conexões, arquivos abertos, tamanho de pedido. Sem limite escolhido, o sistema
  escolhe por você, na pior hora.

## 10. Regras práticas

- Escreva o tamanho esperado dos dados **e** o tamanho que quebra a solução.
- O código mais simples que cabe no orçamento é o certo. Guarde a esperteza para onde a medida pedir.
- Desconfie de toda operação "pequena" dentro de laço.
- Dados bem desenhados deixam o algoritmo óbvio.
