---
name: "engenharia-de-software"
description: "Catálogo de checklists de engenharia de software, tirado de Clean Architecture, DDD, Mythical Man-Month, Pragmatic Programmer e outros. Consulte antes de decidir, especificar, desenhar módulos, escrever ou refatorar código, testar, corrigir bug, estimar, revisar ou entregar, em qualquer projeto."
---

# Engenharia de software: catálogo de checklists

Serve para decidir melhor, não para cumprir ritual. Cada item é uma pergunta que, respondida cedo,
evita um erro caro. O que não muda a sua decisão, pule.

## Como usar

1. **Ache a situação** na tabela e passe o checklist curto dela, aqui mesmo.
2. **Abra o capítulo** quando a decisão for difícil de desfazer, quando um item falhar ou quando
   alguém perguntar o porquê. Leia só o capítulo do assunto.
3. **Olhe o projeto antes do livro.** Convenção, ADR, spec e pedido de quem é dono do produto valem
   mais que qualquer regra daqui. Se a regra contraria o projeto, diga isso e siga o projeto.
4. **Responda com a decisão**, não com o checklist preenchido. Cite o item só quando ele mudou algo
   ou ficou em aberto (exemplo: "M4 falhou: o tipo da biblioteca aparece na assinatura").

**Dose certa.** Um conserto de poucas linhas pede só "Antes de dar por pronto"
e, se for bug, o B6. Uma função nova pede
também a linha dela na tabela. Os capítulos inteiros são para o que muda dados gravados, contrato
público, segurança, dependência central ou semanas de trabalho.

| Situação | Checklist curto | Capítulo |
|---|---|---|
| Escolher entre opções, biblioteca, construir ou usar pronto | Decidir | [01-decidir](referencias/01-decidir.md) |
| Entender um pedido, escrever spec, dar nome às coisas do domínio | Entender | [02-requisitos-e-dominio](referencias/02-requisitos-e-dominio.md) |
| Criar ou dividir módulo, crate, interface, API | Desenhar | [03-modulos-e-dependencias](referencias/03-modulos-e-dependencias.md) |
| Escrever código, tratar erro, estado, concorrência, segurança | Escrever | [04-codigo](referencias/04-codigo.md) |
| Decidir o que testar e como, teste instável | Testar | [05-testes](referencias/05-testes.md) |
| Refatorar, código antigo, dívida, migrar, reescrever | Mudar | [06-mudar-o-que-existe](referencias/06-mudar-o-que-existe.md) |
| Bug, travamento, lentidão, incidente | Depurar | [07-depurar-e-incidentes](referencias/07-depurar-e-incidentes.md) |
| Fatiar, estimar, revisar PR, publicar, trabalhar com agentes | Entregar | [08-planejar-revisar-entregar](referencias/08-planejar-revisar-entregar.md) |
| Dois princípios se contradizem, ou alguém cita "um estudo" | | [09-conflitos-e-mitos](referencias/09-conflitos-e-mitos.md) |
| Ver os princípios aplicados num projeto real | | [10-casos-do-call](referencias/10-casos-do-call.md) |
| Conferir a fonte de uma afirmação | | [11-bibliografia](referencias/11-bibliografia.md) |

Se `referencias/` não estiver ao lado deste arquivo, os capítulos estão em
<https://github.com/ncfcj/call/tree/main/.claude/skills/engenharia-de-software/referencias>.

**Pedido que cai em várias linhas.** Comece pela que pode tornar as outras desnecessárias:
bug de causa desconhecida → **Depurar** antes de estimar ou reescrever; ideia nova → **Decidir** se vale a
pena antes de desenhar; mudança em algo que já tem usuários ou dados → **Mudar** antes de escrever.
Depois abra um segundo capítulo só se a resposta ainda depender dele. Dentro do capítulo, vá direto à seção.

Escala, estilos de arquitetura (monólito, serviços, eventos), disponibilidade e sistemas
distribuídos são assunto da skill de arquitetura de software. Aqui fica o que vale em qualquer
tamanho de sistema.

## As sete ideias que sustentam o resto

1. **O custo do software é o custo de mudá-lo.** Um bom desenho é o que deixa a próxima mudança
   barata. Na dúvida entre duas opções, prefira a mais fácil de trocar depois.
2. **Complexidade é o inimigo**, e ela entra aos poucos. Separe a do problema (essencial) da que nós
   criamos (acidental), e corte a segunda.
3. **Esconda decisões.** Cada módulo guarda uma decisão que pode mudar, atrás de uma interface
   menor que ele.
4. **Passos pequenos com retorno rápido.** Erro achado em minutos tem poucos suspeitos.
5. **Prova antes de opinião.** Reproduza, meça, teste. Sem isso, chame de hipótese.
6. **O rigor segue o custo de errar.** Reversível: decida e siga. Irreversível: pare e pense.
7. **Código é lido por outros.** Quem lê, seja pessoa ou agente, só tem o que está escrito.

## Checklists curtos

### Decidir
- [ ] **D1** O problema está escrito em uma frase, com quem sofre e como se percebe?
- [ ] **D2** Dá para voltar atrás? Quanto custa? Se é barato, decida agora com o que tem.
- [ ] **D3** Há pelo menos duas opções reais, e uma delas é "não fazer nada" ou "fazer o mínimo"?
- [ ] **D4** O critério que decide foi escolhido antes de comparar as opções?
- [ ] **D5** A maior incerteza foi atacada com um teste ou protótipo barato, e não com argumento?
- [ ] **D6** Está escrito o que faria mudar de ideia, e onde a decisão fica registrada (ADR)?

### Entender
- [ ] **R1** Qual é o objetivo por trás do pedido? O que foi pedido é o fim ou um meio?
- [ ] **R2** Há um exemplo concreto do caso normal, de um caso de borda e de um de falha?
- [ ] **R3** Está escrito o que fica de fora?
- [ ] **R4** Cada termo do domínio tem um nome só, igual na conversa, na spec, no código e na tela?
- [ ] **R5** As regras que nunca podem ser violadas (invariantes) estão listadas, com quem as garante?
- [ ] **R6** O que é suposição está marcado como suposição?

### Desenhar
- [ ] **M1** Que decisão este módulo esconde? Sem resposta, talvez ele não deva existir.
- [ ] **M2** A interface é bem menor que o que há por trás dela?
- [ ] **M3** As dependências apontam para o que muda menos e para as regras do negócio, sem ciclo?
- [ ] **M4** Tipos de banco, rede, tela ou biblioteca trocável ficam fora das regras do negócio?
- [ ] **M5** Uma mudança provável mexe em um lugar só?
- [ ] **M6** Tem algo aqui para um futuro que ninguém pediu? Tire.
- [ ] **M7** Quem já usa esta interface continua funcionando, inclusive as versões já instaladas?

### Escrever
- [ ] **C1** Os nomes dizem o que a coisa é, na língua do domínio, sem precisar abrir a definição?
- [ ] **C2** O dado externo vira um tipo válido na entrada, e o resto do código confia nesse tipo?
- [ ] **C3** Todo erro é tratado, ou propagado com contexto? Algum é engolido em silêncio?
- [ ] **C4** O estado mutável é o mínimo, tem um dono só e nenhum valor derivado guardado à toa?
- [ ] **C5** Toda espera tem limite ou cancelamento, e toda fila e cache têm tamanho máximo?
- [ ] **C6** O que foi aberto, criado ou iniciado é fechado também no caminho de erro?
- [ ] **C7** O comentário explica o porquê, e não repete o código?
- [ ] **C8** Permissão é conferida no servidor, a cada acesso, negando por padrão?

### Testar
- [ ] **T1** O teste falha se o comportamento quebrar? Você viu ele falhar?
- [ ] **T2** Ele continua passando se só o interior mudar?
- [ ] **T3** Bordas e caminhos de erro estão cobertos, e não só o caso feliz?
- [ ] **T4** Ele é determinístico: sem `sleep`, relógio real, rede externa ou ordem entre testes?
- [ ] **T5** Lendo só o teste, dá para entender a regra?

### Mudar
- [ ] **X1** Você sabe por que o código atual é assim, antes de removê-lo?
- [ ] **X2** O comportamento atual está preso por testes?
- [ ] **X3** Mudança de estrutura e mudança de comportamento estão em commits separados?
- [ ] **X4** Dados e contratos mudam em três tempos: acrescenta, migra, remove?
- [ ] **X5** Existe um passo de volta, testado, e uma data ou condição para apagar o caminho antigo?

### Depurar
- [ ] **B1** Você leu o erro inteiro e o log, e consegue reproduzir?
- [ ] **B2** O que mudou desde que funcionava? A correção anterior chegou mesmo a quem reclama?
- [ ] **B3** A hipótese prevê algo que pode ser visto ou medido, e isso foi medido?
- [ ] **B4** Uma mudança por vez, com o resultado anotado?
- [ ] **B5** A causa explica **todos** os sintomas?
- [ ] **B6** Tirando a correção, o bug volta? Ficou um teste que o pega?

### Entregar
- [ ] **P1** A primeira fatia atravessa o sistema de ponta a ponta e já serve para alguém?
- [ ] **P2** O maior risco vem primeiro?
- [ ] **P3** A estimativa é uma faixa, com base em algo parecido que já foi feito?
- [ ] **P4** O PR faz uma coisa só, e cabe numa leitura atenta?
- [ ] **P5** Dá para saber, depois de publicado, se funcionou? E desligar ou voltar se não?

## Antes de dar por pronto

- [ ] **F1** Resolve o que foi pedido, conferido contra o pedido original, e nada além disso.
- [ ] **F2** Testes, lint e formatação rodaram **de fato**, e o resultado foi lido.
- [ ] **F3** O caminho real foi exercitado (o app, a rota, o comando), e não só os testes.
- [ ] **F4** O diff inteiro foi relido: sem sobra de depuração, código morto, segredo ou dado pessoal.
- [ ] **F5** Documentação, ADR ou spec que a mudança deixou errados foram corrigidos.
- [ ] **F6** O relato separa o que foi verificado, o que é suposição e o que ficou de fora.

## Sinais de alerta

Quando um destes aparecer, pare e abra o capítulo.

| Sinal | O que costuma ser | Capítulo |
|---|---|---|
| "Só mais um parâmetro booleano" | Abstração errada crescendo | 06 |
| Uma mudança pequena toca muitos arquivos | Decisão espalhada | 03 |
| Difícil achar um bom nome | Responsabilidade mal definida | 03 |
| "Depois a gente trata o erro" | Onde nascem as falhas graves | 04 |
| O teste precisa de muitos dublês | Regra misturada com entrada e saída | 05 |
| "Rodei de novo e passou" | Teste instável, ou corrida no código de verdade | 05 |
| Segundo conserto que não resolveu | Programação por coincidência | 07 |
| "Está 90% pronto", de novo | Marco sem critério objetivo | 08 |
| Vontade de reescrever tudo | Código não entendido, ou limite que ninguém provou | 06 |
| A versão nova vai ter tudo o que faltou na antiga | Efeito do segundo sistema | 06 |
| A decisão volta à mesa toda semana | Faltou registrar | 01 |

## O nível de prova

Os capítulos marcam a origem do que afirmam. Não trate tudo com o mesmo peso:

- **[estudo]**: medição publicada. Vale para o cenário dela.
- **[livro]**: experiência ou argumento de um autor respeitado, em livro ou artigo. Forte, mas não é medição.
- **[clássico]**: artigo que fundou a ideia, por argumento e exemplo, sem medição.
- **[prática]**: costume documentado de uma empresa ou comunidade.
- **[contestado]**: há fonte séria do outro lado. Veja o capítulo 09.
- **[nosso]**: aconteceu no Call.
- Sem marca: raciocínio desta skill, para usar com julgamento.
