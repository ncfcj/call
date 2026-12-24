# CPU: como as instruções são executadas

Sumário: 1. Da instrução ao resultado · 2. Paralelismo dentro de um núcleo · 3. Desvios · 4. SIMD ·
5. Onde o tempo se perde · 6. Núcleos, SMT, P e E · 7. Frequência e calor · 8. Entrar no sistema ·
9. Regras práticas

## 1. Da instrução ao resultado

O modelo básico tem cinco passos: **buscar** a instrução na memória, **decodificar**, **ler** os
operandos nos registradores, **executar** e **gravar** o resultado. [livro]

- **Registradores** são o único lugar onde a CPU faz conta. São poucas dezenas visíveis ao programa
  e custam até 1 ciclo. Todo o resto precisa ser carregado antes.
- O **conjunto de instruções** (x86-64, ARM64) é o contrato. A **microarquitetura** (Golden Cove,
  Zen 5) é como aquele chip cumpre o contrato. O mesmo programa roda nos dois Intel e AMD, com custos
  diferentes por instrução.
- No x86, as instruções são quebradas em **micro-operações**. Um cache guarda as já decodificadas,
  então laço pequeno e quente não paga a decodificação de novo.

O **pipeline** faz isso como linha de montagem: enquanto uma instrução executa, a próxima decodifica.
Um pipeline fundo permite frequência alta, mas custa caro esvaziar quando a CPU erra o caminho.

## 2. Paralelismo dentro de um núcleo

Um núcleo moderno não executa em ordem nem uma por vez.

- **Superescalar:** Golden Cove decodifica 6 instruções por ciclo, faz 3 leituras e 2 escritas de
  memória por ciclo e tem 5 unidades de conta inteira. [golden-cove]
- **Fora de ordem:** ele olha uma janela de até 512 micro-operações e executa a que tiver os dados
  prontos. O resultado só vira oficial na ordem do programa. [golden-cove]
- **Especulativo:** ele adivinha os desvios e segue em frente.

Três consequências que decidem o desempenho:

**A dependência é o limite, não a quantidade de instruções.** Se cada conta precisa do resultado da
anterior, a CPU não tem o que adiantar. Somar um vetor com um acumulador só cria uma corrente; com
quatro acumuladores, são quatro correntes ao mesmo tempo. Em inteiros o compilador faz isso
sozinho. Em ponto flutuante não, porque mudaria o arredondamento.

**A janela esconde o L2, às vezes o L3, nunca a RAM.** Com 6 instruções por ciclo, 512 entradas
enchem em uns 85 ciclos. Uma ida à RAM de 80 ns a 5 GHz são 400 ciclos: a janela enche e o núcleo
para. [conta]

**Leituras independentes se sobrepõem; ponteiro atrás de ponteiro, não.** Ler 10 endereços já
conhecidos custa pouco mais que ler um. Seguir uma lista encadeada de 10 nós custa 10 idas inteiras.

## 3. Desvios

Cada `if`, laço, `match` e chamada virtual é um desvio. A CPU aposta no destino com base no
histórico. Acertando, custa quase nada. Errando, joga fora o que adiantou: **15 a 20 ciclos** nos
Intel desde o Haswell [agner]. No `medir.rs`, o mesmo laço foi
de 0,6 a 0,8 ns para 4 a 6 ns por elemento só por embaralhar os dados: de 7 a 10 ns por erro, naquele Xeon mais lento. [medido]

O que fazer, nesta ordem:

1. **Nada**, se o desvio é previsível. Checar limite de vetor e tratar erro raro sai quase de graça.
2. **Tirar o desvio de dentro do laço.** Decida o modo uma vez, fora, e rode o laço certo.
3. **Agrupar por tipo.** Processar todos os de um tipo e depois os de outro torna o desvio previsível.
4. **Trocar por conta** (`min`, `max`, máscara, seleção). Vale só para desvio imprevisível: a versão
   sem desvio sempre faz os dois lados e cria dependência de dados.

**Execução especulativa e segurança:** o trabalho descartado deixa rastro no cache. É a base do
Spectre. A defesa vem de atualizações do sistema, do compilador e do microcódigo, e de não pôr segredo no mesmo processo que
roda código não confiável. **Outro problema, parecido:** o tempo de execução revela dados mesmo sem especulação. Por isso
compare segredo em tempo constante, com função de biblioteca, nunca com `==` ou laço que para no primeiro byte diferente.

## 4. SIMD

Uma instrução, vários dados. O AVX2 trabalha com 256 bits: 8 números de 32 bits, ou 32 bytes de
pixel. O NEON, no ARM, tem 128 bits. O AVX-512 dobra o AVX2, mas não existe em todo desktop: a ficha
do i9-12900K, por exemplo, lista só até AVX2. [12900k]

- O ganho vem em trabalho uniforme: pixel, áudio, texto, soma de verificação, criptografia.
- O compilador vetoriza sozinho quando o laço é simples, os dados são contíguos, o tamanho é
  conhecido antes de começar e não há chamada opaca nem saída no meio.
- Dados separados por campo (ver memoria.md) vetorizam bem. Structs misturadas, mal.
- Distribuir binário exige escolher: compilar para o mínimo comum ou **detectar em tempo de
  execução** e ter uma versão alternativa. Compilar com "nativo" e distribuir quebra em PC antigo.
- Antes de escrever à mão, use a biblioteca que já faz: `memcpy`, busca de byte, conversão de cor,
  codec. Elas já escolhem a versão certa para o processador.
- Se o limite é a RAM, SIMD não ajuda: a conta fica mais rápida e espera mais.

## 5. Onde o tempo se perde: o método Top-Down

A cada ciclo o núcleo tem vagas para micro-operações. Cada vaga cai em uma de quatro caixas
[topdown]:

| Caixa | O que significa | Faixa normal em app de desktop | O que fazer se passar |
|---|---|---|---|
| Concluída (Retiring) | Trabalho útil | 20 a 50% | Se é alta e ainda está lento, reduza trabalho: algoritmo, SIMD |
| Presa no fim (Back-End Bound) | Esperando dado ou unidade de conta | 20 a 40% | Quase sempre memória: layout, tamanho, ordem de acesso |
| Presa no começo (Front-End Bound) | Faltou instrução pronta | 5 a 10% | Código demais, muita generalização ou chamada indireta |
| Especulação errada (Bad Speculation) | Desvio errado | 5 a 10% | Seção 3 |

Em servidor e banco de dados, a faixa normal de Back-End vai de 20 a 60%. As faixas são guia da
Intel, não limite.

O Gerenciador de Tarefas mostra "ocupado" para as quatro. Um núcleo a 100% pode estar com três
quartos das vagas vazias.

## 6. Núcleos, SMT, P e E

- **SMT (Hyper-Threading):** duas threads dividem as unidades e os caches de um núcleo. Ajuda quando
  elas esperam memória em momentos diferentes. Não é um segundo núcleo: um i9-12900K mostra 24
  processadores e tem 16 núcleos. [12900k]
- **Núcleos de tipos diferentes:** os P são rápidos, os E economizam energia e espaço. O mesmo trecho
  pode levar tempos bem diferentes conforme onde cai. Dividir trabalho em partes iguais faz todos
  esperarem o núcleo lento: prefira pedaços pequenos numa fila, em que quem termina pega mais.
- **O Windows escolhe o núcleo pela qualidade de serviço da thread** [qos]:

| Situação da janela | Nível | Efeito |
|---|---|---|
| Em foco, ou tocando som | Alto | Desempenho normal |
| Visível, sem foco | Médio | Entre os dois |
| Minimizada ou toda coberta, **e sem som** | Baixo | Na bateria, núcleo E e frequência econômica |
| Serviço em segundo plano | Utilitário (Windows 11 22H2) | Na bateria, núcleo E e frequência econômica |
| Marcada como Eco pelo app | Eco | Sempre núcleo E e frequência econômica |

  Threads de áudio com prazo registradas no agendador multimídia (MMCSS) recebem o nível Deadline; as de multimídia em lote,
  o nível Media, com frequência reduzida. Thread com
  prazo deve ser declarada ao sistema; subir prioridade às cegas tira tempo de outra coisa.

- **Afinidade fixa** (prender a thread a um núcleo) quase sempre piora num app de desktop: o
  agendador perde a chance de desviar de um núcleo ocupado.

## 7. Frequência e calor

A frequência muda com carga, temperatura e energia. O i9-12900K vai de 125 W de base a 241 W em
turbo [12900k]. Efeitos práticos:

- Um teste curto mede o turbo. Uma chamada de uma hora mede o regime. Rode testes de carga por 10
  minutos ou mais antes de concluir.
- Todos os núcleos ocupados rodam mais devagar que um só. Escala de threads nunca é linear perfeita.
- Notebook na bateria é outra máquina. Meça nela também.
- Gastar menos CPU também é silêncio de ventoinha, bateria e o jogo do usuário rodando melhor.

## 8. Entrar no sistema operacional

O programa roda em modo usuário; dispositivos e memória dos outros são do núcleo do sistema.

- **Chamada ao sistema:** troca de modo, trabalho, volta. Custa de dezenas a centenas de
  nanossegundos só na passagem [livro], mais com as proteções contra Spectre e Meltdown [io_uring], e suja caches.
- **Interrupção:** um dispositivo avisa, o núcleo para o que fazia, atende e volta.
- **Troca de contexto:** guardar uma thread e carregar outra. O custo direto é pequeno; o indireto é
  voltar com o cache frio.
- **Falta de página:** ver memoria.md.

A regra é **agrupar**: um `write` de 64 KiB em vez de mil de 64 bytes. Um pacote por chamada só se
justifica quando o atraso manda. Ler o relógio, na maioria dos sistemas, não entra no núcleo: no
Windows o custo é de dezenas a poucas centenas de ciclos, mas sobe para perto de 1 µs quando o
sistema não confia no contador da CPU. [qpc]

## 9. Regras práticas

- Ache o trecho quente com um perfil. Intuição sobre qual linha é lenta erra com frequência.
- Primeiro faça menos trabalho, depois acesse menos memória, depois faça em paralelo, e só então
  conte instruções.
- Leia o código gerado quando a dúvida for "o compilador fez isso?". Não adivinhe.
- Compare sempre versões otimizadas. Versão de depuração mede outra coisa.
- Use `black_box` ou equivalente em microteste: o compilador apaga conta cujo resultado ninguém usa.
