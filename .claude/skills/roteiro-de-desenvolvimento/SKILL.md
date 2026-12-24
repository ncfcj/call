---
name: roteiro-de-desenvolvimento
description: Roteiro obrigatório para criar, mudar, corrigir ou remover código, do pedido à entrega, em seis passos, que são contexto e perguntas, busca do que já existe, plano sem quebrar nada, código mais simples, testes e revisão. Usar antes de escrever a primeira linha, em qualquer funcionalidade, bug, refatoração ou script.
---

# Roteiro de desenvolvimento

Seis passos, nesta ordem, em toda mudança de código. Nenhum é pulado. O que muda com o tamanho da tarefa é o tempo gasto em cada um.

Cada passo termina numa **porta**: uma condição que precisa ser verdade para seguir. Porta que não abre significa voltar ou perguntar, nunca seguir assim mesmo.

Em tarefa pequena, este arquivo basta. Abra um capítulo quando a porta não abrir ou o assunto for difícil de desfazer. No Call e no Nexus, comece por [no-call-e-nexus.md](referencias/no-call-e-nexus.md), só na seção do passo em que você está.

Copie esta lista para o seu acompanhamento e marque conforme avança:

```
- [ ] 1. Contexto: entendi o pedido e perguntei o que faltava
- [ ] 2. Busca: conferi se já existe
- [ ] 3. Plano: sei o que muda, o que não pode quebrar e como vou provar
- [ ] 4. Código: o mais simples que resolve
- [ ] 5. Testes: a suíte cobre o novo e o antigo continua passando
- [ ] 6. Revisão: reli o diff com a skill de refatoração e qualidade
```

## 1. Busque contexto e pergunte

1. Leia o pedido inteiro e o que ele cita: spec, issue, log, imagem, conversa.
2. Leia as regras do projeto (`CLAUDE.md`, ADRs, documentação da área) e o código que será tocado.
3. Se for bug, reproduza ou ache a prova dele antes de pensar na correção.
4. Escreva em uma ou duas frases o que muda para quem usa e como se sabe que ficou pronto.
5. Separe o que falta saber:
   - **O código, a documentação ou uma busca respondem:** descubra sozinho. Não pergunte.
   - **Só o usuário responde, e a resposta muda o que será construído:** pergunte.
   - **Só o usuário responde, mas qualquer resposta é fácil de trocar depois:** escolha, siga e avise o que escolheu.

Pergunte tudo de uma vez, com opções concretas, a sua recomendação e o que cada opção causa. Sem resposta, não escreva código que dependa dela. Enquanto espera, adiante os passos 2 e 3, que só leem.

Não invente pergunta para cumprir tabela. Se nada falta, diga o que entendeu e siga.

**Porta:** você consegue dizer o que será feito, o que fica de fora e como conferir, sem "acho que".

Como perguntar bem, e o que perguntar em cada tipo de tarefa: [contexto-e-busca.md](referencias/contexto-e-busca.md).

## 2. Verifique se já existe

Procure antes de criar, de mais de um jeito, porque o que existe pode ter outro nome:

- pelo **nome** e por sinônimos, em português e em inglês;
- pelo **comportamento**: quem já lê, grava ou mostra esse dado;
- pelo **texto da tela**, rota, evento, tabela ou configuração;
- na **biblioteca padrão** e nas dependências que o projeto já usa;
- no que está **a caminho ou já foi descartado**: PRs abertos, specs, backlog, ADRs e histórico do git.

| Achou | Faça |
|---|---|
| O pedido inteiro, já pronto | Não escreva nada. Rode o teste que prova, mostre onde está e vá para o relato. Os passos 3 a 6 ficam sem objeto |
| Uma peça que resolve parte | Use. Se o nome dela ficou estreito para o novo uso, renomear faz parte da mudança só quando você a usa agora. Senão, ofereça |
| Pronto num dos programas, faltando nos outros | Leve a mesma regra para os que faltam, de preferência no pedaço comum, sem mexer em quem já está certo |
| Algo que resolve quase tudo | Estenda, se os dois casos mudam pelo mesmo motivo e quem já usa não é afetado |
| Algo parecido, que muda por outro motivo | Escreva separado e diga por que não juntou |
| O mesmo trabalho num PR aberto | Pare e avise. Não faça em paralelo |
| Uma decisão anterior contra a ideia | Mostre a decisão ao usuário e pergunte se ela mudou |

**Porta:** você diz o que procurou, onde, e o que vai reaproveitar. "Não achei" só vale com a lista do que foi procurado.

## 3. Planeje sem quebrar o que existe

1. Liste quem usa o que você vai mudar: chamadas, telas, outros programas, **versões já instaladas** e dados já gravados.
2. Rode os testes da área antes de mexer. O que já falha hoje precisa ser conhecido agora.
3. Escreva o plano curto: o que muda, em quais arquivos, em que ordem, o que **não** muda, o maior risco e como cada parte será conferida.
4. Se couber, divida em fatias que funcionam sozinhas.

**Se algo que funciona hoje vai quebrar, pare e pergunte.** Vale também para mudança de comportamento que ninguém pediu, perda de dado ou remoção de algo que parece sem uso. Leve ao usuário:

```
O que quebra: <funcionalidade, e para quem>
Por quê: <a causa, com arquivo e linha>
Opções: A) ... B) ... C) não fazer
Recomendo: <uma delas, e o motivo>
```

A escolha é do usuário, mesmo quando a resposta parece óbvia. "Ninguém mais usa isso", dito no pedido, é uma informação a conferir, e não a decisão: se você achou quem use, mostre e pergunte. Vale como decisão quando ele já sabe o que quebra e para quem.

Não apague nem mude o teste que acusou o problema.

Quando o plano mexe em dado gravado, em segurança ou em algo difícil de desfazer, mostre-o antes de programar. Mudança de contrato entre programas também, a não ser que você tenha **provado**, com o formato antigo, que nada quebra: aí siga, e conte a prova no relato. Nos outros casos, siga.

**Porta:** nenhuma quebra conhecida está sem decisão do usuário, e cada parte do plano tem um jeito de ser conferida.

Mapa do que costuma quebrar, e como mudar em etapas: [plano-e-impacto.md](referencias/plano-e-impacto.md).

## 4. Escreva o código mais simples que resolve

O código mais barato de manter é o que não foi escrito. Desça esta escada e pare no primeiro degrau que resolve:

1. Não fazer: o problema existe mesmo?
2. Apagar ou configurar algo que já existe.
3. Usar o que o repositório já tem.
4. Usar a biblioteca padrão.
5. Usar uma dependência que o projeto já tem.
6. Escrever o mínimo novo.
7. Trazer uma dependência nova, com o motivo e a manutenção conferidos.

Ao escrever:

- Só o que foi pedido. Nada de opção, parâmetro, camada ou `trait` para um futuro que ninguém pediu.
- Siga o jeito do código vizinho: nomes, erros, organização.
- Melhoria fora do pedido não entra no diff. Anote e ofereça depois.
- Se a estrutura atual atrapalha, primeiro arrume sem mudar o comportamento, num commit próprio. Depois faça a mudança.
- **Simples não é incompleto.** Tratamento de erro, validação do que vem de fora, permissão e limite de tamanho fazem parte do mínimo.

O plano estava errado? Volte ao passo 3. Não improvise por cima.

**Porta:** cada linha do diff existe por causa do pedido, e você não consegue tirar nenhuma sem perder algo pedido.

## 5. Monte a suíte de testes

Use a skill [`testes-de-codigo`](../testes-de-codigo/SKILL.md) para escolher o tipo e escrever bem. O mínimo, sempre:

- **Prove o novo:** um teste para o caso normal, um para cada borda que existe de verdade e um para cada falha esperada.
- **Proteja o antigo:** o que você listou no passo 3 precisa de teste. Se não tinha, escreva um que prenda o comportamento atual e veja-o passar no código de antes.
- **Bug:** o teste reproduz o defeito e falha sem a correção.
- **Veja cada teste novo falhar** pelo menos uma vez, pelo motivo certo. Desfaça a mudança ou estrague a regra por um instante.
- **Rode** os testes da área durante o trabalho, e os portões do projeto antes de entregar. Leia a saída.

Pode escrever o teste antes do código, junto com o passo 4. O passo só fecha com a suíte inteira pronta.

**Um teste antigo falhou?** Ou você quebrou algo, e volta ao passo 4, ou o comportamento mudou de propósito, e o usuário já aprovou no passo 3. Nunca enfraqueça, ignore ou apague um teste para ficar verde, nem escreva código que só satisfaz o teste.

**Não dá para automatizar** (interface, som, placa de vídeo, outro PC)? Separe a regra numa função pura e teste a função. Para o resto, escreva o roteiro de conferência à mão e diga que ele ainda não foi feito.

**Porta:** você viu os testes novos falharem e depois passarem, e os antigos continuam verdes.

## 6. Revise o próprio código

1. Releia o pedido original e depois o diff inteiro, linha por linha, como se outra pessoa tivesse escrito.
2. Aplique a skill [`refatoracao-e-qualidade`](../refatoracao-e-qualidade/SKILL.md). Em Rust, também a [`rust-performatico`](../rust-performatico/SKILL.md).
3. Procure nesta ordem: está **errado**? falta algo **pedido**? sobra algo **não pedido**? dá para **simplificar**? está **claro**?
4. Corrija o que afeta correção, pedido ou clareza. Não refatore por gosto: revisão que sempre acha algo para mudar acaba criando complexidade.
5. Mudou código na revisão? Rode de novo os testes afetados.
6. Confira o comportamento real quando der: abra o app, chame a rota, rode o comando.

**Porta:** você defenderia cada linha, e os testes rodaram depois da última mudança.

Se uma dessas skills não estiver disponível, use os mínimos em [codigo-testes-e-revisao.md](referencias/codigo-testes-e-revisao.md).

## O relato final

Curto, com o resultado primeiro:

- o que mudou para quem usa;
- o que foi reaproveitado, ou por que foi preciso criar;
- o que foi conferido, com o comando e o resultado;
- o que **não** foi conferido, e o que você escolheu sem perguntar.

Se você parou para perguntar, o relato é a pergunta: primeiro que nada foi mudado (ou o que foi), depois o que quebra, as opções e a recomendação.

"Pronto" só com prova. Teste que não rodou é "não rodei", com o motivo.

## Quanto gastar em cada passo

| Tarefa | Como fica |
|---|---|
| Texto, comentário, ajuste de uma linha sem efeito em regra | Os seis passos em poucos minutos. O plano é uma frase. Diga qual teste existente cobre, ou por que nenhum se aplica |
| Bug | Mais tempo no passo 1 (reproduzir) e no 5 (o teste que falha antes) |
| Funcionalidade | Todos por inteiro, em fatias |
| Refatoração | O passo 5 vem protegido desde o 3: a suíte do comportamento atual precisa existir antes de mexer |
| Dado gravado, segurança, contrato sem prova de que nada quebra | O plano é mostrado ao usuário antes do código |

## Quando voltar

| Você percebeu que... | Volte para |
|---|---|
| O pedido tem dois sentidos, ou a causa do bug era outra | 1 |
| Já existe algo que faz isso | 2 |
| A mudança atinge alguém que não estava no plano, ou vai quebrar algo | 3 |
| O diff cresceu muito além do plano | 3 |
| O teste é difícil de escrever | 4: o código está misturando responsabilidades |
| A segunda correção também não resolveu | 1: falta entender, não tentar |

## Onde está cada coisa

| Arquivo | Conteúdo |
|---|---|
| [contexto-e-busca.md](referencias/contexto-e-busca.md) | Passos 1 e 2: perguntas por tipo de tarefa e técnicas de busca |
| [plano-e-impacto.md](referencias/plano-e-impacto.md) | Passo 3: o que costuma quebrar, mudança em etapas, modelo de plano |
| [codigo-testes-e-revisao.md](referencias/codigo-testes-e-revisao.md) | Passos 4 a 6: decisões de simplicidade e os mínimos de teste e revisão |
| [no-call-e-nexus.md](referencias/no-call-e-nexus.md) | Comandos, superfícies que quebram e um exemplo completo no Call e no Nexus |
| [fontes.md](referencias/fontes.md) | De onde vem cada recomendação e o peso da prova |

Fora do repositório do Call, os capítulos e as skills citadas estão em <https://github.com/ncfcj/call/tree/main/.claude/skills>. As regras do projeto em que você está valem mais que este roteiro. Quando as duas se chocarem, diga isso e siga o projeto.
