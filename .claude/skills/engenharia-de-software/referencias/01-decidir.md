# 01. Decidir

Para escolher entre opções, adotar uma biblioteca, construir ou usar pronto, e registrar o porquê.

## 1. Quanto rigor a decisão merece

Pergunte primeiro se dá para voltar atrás. Bezos separa as portas de mão dupla, que pedem processo
leve, das de mão única, que pedem cuidado. Também sugere decidir com cerca de 70% da informação que
se gostaria de ter, porque esperar por 90% costuma sair mais caro que corrigir o rumo. [prática]

| Tipo | Exemplos | Como decidir |
|---|---|---|
| Reversível em horas | Nome interno, layout, algoritmo atrás de uma interface | Decida, faça e diga o que fez |
| Reversível com custo | Biblioteca central, estrutura de crates, formato de log | Compare duas opções, escreva um parágrafo |
| Difícil de reverter | Formato de dado gravado, protocolo com apps já instalados, criptografia, chave de assinatura | Checklist completo, protótipo e ADR |
| Irreversível | Apagar dados, publicar segredo, mandar mensagem a usuários | Aprovação de quem é dono, cópia de segurança testada e ensaio |

**Truque que mais rende: transforme a de mão única em mão dupla.** Uma interface na frente da
biblioteca, uma chave que liga e desliga, um campo de versão no formato, o caminho antigo vivo por
algumas versões. O *Pragmatic Programmer* resume assim: não existem decisões finais. [livro]

O custo dessa proteção também conta. Só pague por ela onde a troca é plausível.

## 2. Checklist completo

**Enquadrar**
- [ ] O problema está descrito sem citar a solução.
- [ ] Sabemos o que acontece se nada for feito, e em quanto tempo.
- [ ] Estão separados: requisito de verdade, preferência e hábito.
- [ ] Quem decide está claro. Se a escolha muda o objetivo do produto, é da pessoa dona dele.

**Gerar opções**
- [ ] Pelo menos duas opções diferentes de verdade. Ousterhout recomenda desenhar duas vezes: a
      segunda ideia melhora a primeira, mesmo quando perde. [livro]
- [ ] Uma opção é a mais simples que poderia servir.
- [ ] Uma opção é usar o que o projeto já tem.

**Comparar**
- [ ] Os critérios vieram antes das notas, são poucos e estão em ordem de peso.
- [ ] Cada opção tem o seu pior defeito escrito.
- [ ] O custo inclui os anos de manutenção, e não só a construção.
- [ ] A pergunta que mais muda a resposta foi testada, e não discutida.

**Fechar**
- [ ] Pré-morte: "passaram seis meses e isso deu errado; por quê?". Escreva as três causas mais
      prováveis e trate a primeira. A técnica é do Gary Klein. O estudo de 1989 que ele cita achou cerca de 30% **mais**
      causas ao imaginar o fato já ocorrido. [estudo, por fonte secundária]
- [ ] O sinal de que a decisão envelheceu está escrito: um número, um evento ou uma data.
- [ ] A decisão está registrada onde a próxima pessoa vai procurar.

## 3. Construir, usar pronto ou adaptar

Brooks põe "comprar em vez de construir" entre os poucos ataques à parte essencial da
complexidade. [livro] O DDD dá o critério de onde investir: construa o **domínio principal**, o que faz o
produto ser escolhido, e use pronto no **subdomínio genérico**. [livro]

- [ ] Isto é o diferencial do produto? Se não, a resposta padrão é usar pronto.
- [ ] A versão pronta cobre o caso **difícil** (rede ruim, borda, volume), e não só a demonstração?
- [ ] Quanto do que ela traz será usado? Dependência grande para uso pequeno é dívida.
- [ ] Construir: quem mantém daqui a dois anos? O que ela faz por nós sem percebermos?

**Adotar uma dependência**
- [ ] Última versão, frequência de lançamentos e tempo de resposta a falhas de segurança.
- [ ] Licença compatível com a do projeto.
- [ ] Quantas dependências ela arrasta, e se roda código na compilação.
- [ ] O que acontece se for abandonada: dá para trocar, congelar ou manter um fork?
- [ ] Fica atrás de uma interface nossa **se** for central e trocável. Não embrulhe tudo: uma
      biblioteca estável de uso geral pode ser usada direto.
- [ ] Um protótipo provou o ponto mais arriscado, com os nossos dados e no nosso ambiente.

## 4. Protótipo ou tiro traçante

São coisas diferentes, e confundi-las custa caro. [livro: Pragmatic Programmer]

| | Protótipo | Tiro traçante |
|---|---|---|
| Para quê | Responder uma pergunta | Ligar todas as camadas, fino, de ponta a ponta |
| Qualidade | Descartável | De produção |
| Destino | Lixo, depois da resposta | Vira o esqueleto do sistema |

- [ ] A pergunta do protótipo está escrita, com o resultado que dirá sim ou não.
- [ ] O protótipo mora numa pasta que diz que é descartável.
- [ ] Ninguém promove protótipo a produto sem reescrever ou revisar como código novo.

## 5. Registrar: ADR

Michael Nygard propôs um texto de uma ou duas páginas para cada decisão que afeta estrutura,
qualidades do sistema, dependências, interfaces ou técnica de construção. [prática]

```markdown
# NNNN: A decisão, em uma frase afirmativa
Status: proposto | aceito (data) | substituído por NNNN

## Contexto
As forças em jogo, sem defender um lado. Números e restrições.

## Decisão
O que vamos fazer, em voz ativa.

## Alternativas descartadas
Cada uma com o motivo real de ter perdido.

## Consequências
O que melhora, o que piora, e o sinal de que devemos rever.
```

- [ ] Decisão revogada não se apaga: marca-se como substituída, com o link da nova.
- [ ] O contexto permite que alguém discorde com conhecimento.
- [ ] Nem toda escolha pede ADR. Se é barata de desfazer, a mensagem do commit basta.

## 6. Armadilhas de julgamento

| Armadilha | Como aparece | Defesa |
|---|---|---|
| Custo afundado | "Já investimos tanto nisso" | Pergunte: começando hoje, eu escolheria isto? |
| Ancoragem | O primeiro número vira a referência | Estime antes de ouvir o número do outro (cap. 08) |
| Confirmação | Só se procura o que apoia a ideia | Procure o teste que a derrubaria |
| Novidade | A ferramenta nova parece resolver tudo | Que defeito **dela** já conhecemos? |
| Autoridade | "O Google faz assim" | Temos o problema e a escala deles? |
| Solução à procura de problema | A tecnologia veio antes do motivo | Volte ao D1 |
| Consenso por cansaço | Vence quem insiste mais | Discorde, registre e comprometa-se, ou leve a quem decide |
| Remover sem entender | "Isso aqui não serve para nada" | Cerca de Chesterton: descubra por que foi posta antes de tirar |

## 7. Como apresentar a decisão a quem escolhe

1. A recomendação, na primeira frase.
2. O motivo que pesou mais.
3. O que se perde com ela.
4. A alternativa que quase ganhou, e quando ela seria melhor.
5. O que é fato medido e o que é palpite.
