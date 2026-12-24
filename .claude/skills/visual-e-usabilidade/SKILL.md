---
name: visual-e-usabilidade
description: Consultar antes de criar, mudar ou revisar qualquer tela, cor, paleta, fonte, ícone, layout, animação ou texto de interface, e em dúvidas de usabilidade e acessibilidade, no desktop (iced), no Android (Compose) e na web.
---

# Visual e usabilidade

Base técnica para desenhar e revisar telas pensando em quem usa. Pesquisa de 24/12/2026. Este arquivo
traz o essencial; os capítulos em `referencias/` trazem o porquê, os números e as fontes.

Se a pasta `referencias/` não estiver ao lado deste arquivo, leia os capítulos em
`https://raw.githubusercontent.com/ncfcj/call/main/.claude/skills/visual-e-usabilidade/referencias/<arquivo>`.
O medidor de cores e as paletas ficam em `scripts/`, no mesmo endereço.

## Como usar

**Vai mudar uma tela?** Siga estes passos, na ordem:

1. **Tarefa.** Escreva em uma frase quem usa, para fazer o quê, em que situação. No Call, muita gente
   usa com um jogo na frente, olhando de relance.
2. **O que já existe.** Veja a tela de hoje, os tokens e os componentes prontos. Uma tela nova usa as
   peças da casa; uma peça nova precisa de motivo.
3. **Direção.** Há decisão de visual tomada? Ela vale mais que o gosto deste texto. No Call, veja o
   [16](referencias/16-no-call.md).
4. **Estrutura antes de cor.** Ordem, agrupamento e tamanho resolvem a tela em tons de cinza. Só depois
   vem a cor.
5. **Todos os estados.** Vazio, carregando, erro, cheio, sem permissão, nome comprido, foco e mudo
   ([07](referencias/07-componentes-e-estados.md)).
6. **Meça.** Contraste com `scripts/paletas.py`, alvo de toque, teclado, letra grande.
7. **Olhe.** Tire a captura e compare antes e depois, no tamanho mínimo da janela e num grande. Revisar
   só o código não mostra desalinhamento.
8. **Confira a lista de entrega** do [15](referencias/15-avaliar-e-medir.md).

**É uma pergunta ou decisão?** Ache o capítulo, abra antes de responder e separe norma, estudo e gosto.

| O assunto é | Capítulo |
|---|---|
| Por onde começar, princípios, como decidir entre duas opções | [01-principios-e-processo.md](referencias/01-principios-e-processo.md) |
| O que o olho agrupa, quanto a memória aguenta, tempo de clicar e de escolher | [02-percepcao-e-cognicao.md](referencias/02-percepcao-e-cognicao.md) |
| Contraste, OKLCH, montar uma rampa, modo escuro, daltonismo, significado das cores | [03-cor.md](referencias/03-cor.md) |
| Oito paletas prontas e medidas, paletas conhecidas e suas licenças | [04-paletas.md](referencias/04-paletas.md) |
| Fonte, tamanho, entrelinha, pares de fontes livres, números | [05-tipografia.md](referencias/05-tipografia.md) |
| Espaço, alinhamento, densidade, raio, profundidade, ícones | [06-layout-e-forma.md](referencias/06-layout-e-forma.md) |
| Botão, campo, lista, menu, diálogo, dica, aviso, vazio, carregando, erro | [07-componentes-e-estados.md](referencias/07-componentes-e-estados.md) |
| Texto de tela, mensagem de erro, desfazer, primeira vez, padrões enganosos | [08-texto-e-confianca.md](referencias/08-texto-e-confianca.md) |
| Animação, espera, tempo de resposta | [09-movimento-e-tempo.md](referencias/09-movimento-e-tempo.md) |
| WCAG, normas brasileiras, teclado, leitor de tela, daltonismo, letra grande | [10-acessibilidade.md](referencias/10-acessibilidade.md) |
| Tema, estilos, fontes, foco e limites do iced; bibliotecas do ecossistema | [11-iced.md](referencias/11-iced.md) |
| Tema, componentes, toque e testes no Jetpack Compose com Material 3 | [12-compose.md](referencias/12-compose.md) |
| Produtos para estudar, identidade própria, cara de tela genérica, Hallmark, galerias | [13-referencias-visuais.md](referencias/13-referencias-visuais.md) |
| Chat, chamada de voz, vídeo, tela compartilhada, notificação | [14-chat-voz-e-video.md](referencias/14-chat-voz-e-video.md) |
| Revisão heurística, teste com pessoas, métricas, lista de entrega | [15-avaliar-e-medir.md](referencias/15-avaliar-e-medir.md) |
| O visual do Call hoje, o que está decidido, o que está em aberto | [16-no-call.md](referencias/16-no-call.md) |
| Livros, artigos, normas e sistemas de design | [bibliografia.md](referencias/bibliografia.md) |

**Outras skills:** hardware, permissões, ciclo de vida e o comportamento do sistema no celular ficam na
`desenvolvimento-mobile`. Custo de desenhar e de memória, na `fundamentos-de-computacao`. Gráficos e
painéis de dados têm regras próprias que não estão aqui.

**Legenda da origem:** **[norma]** WCAG, ISO, ABNT · **[estudo]** artigo com medição · **[livro]** ·
**[produto]** documentação ou relato do fabricante · **[código]** lido na versão citada · **[conta]**
calculado aqui · **[nosso]** código ou decisão do Call · **[prática]** costume da área, sem uma fonte
única. Prática e gosto se discutem; norma e conta, não.

## As doze ideias que resolvem quase tudo

1. **A tela existe para uma tarefa.** Beleza não conserta tela ruim de usar. Num experimento com 80
   pessoas, foi a usabilidade que mudou a nota de beleza, e não o contrário. [estudo: Tuch et al., 2012]
2. **Uma coisa é a mais importante.** Se tudo tem destaque, nada tem. Uma ação principal por tela.
3. **Perto quer dizer junto.** O espaço entre os itens explica a estrutura antes de qualquer linha ou
   caixa. O espaço de dentro do grupo é menor que o de fora.
4. **Diferente tem que significar algo.** Cor, tamanho e peso são sinais. Duas coisas iguais têm a mesma
   aparência, e uma aparência nova pede um motivo.
5. **Cor nunca trabalha sozinha.** Cerca de 8% dos homens de origem europeia têm daltonismo
   vermelho-verde. [estudo: Birch, 2012] Some forma, ícone ou palavra.
6. **Contraste se mede, não se acha.** Texto 4,5:1; ícone, foco e borda que identifica 3:1, no pior
   fundo em que aparecem. [norma: WCAG 2.2]
7. **Mostre o estado sempre.** Mudo, transmitindo, sem conexão: a pessoa não pode ter que adivinhar.
8. **Reconhecer é mais fácil que lembrar.** Rótulo visível vence ícone sozinho, menos nos poucos ícones
   que todo mundo conhece.
9. **Deixe desfazer.** Vale mais que perguntar "tem certeza?". Confirme só o que não tem volta.
10. **Diga o que houve e o que fazer.** Um erro sem próximo passo é um beco.
11. **Todo valor é um token.** Cor, espaço, raio e fonte com nome, num lugar só. É o que permite trocar o
    visual sem caçar números.
12. **Teste com gente.** Uma pessoa tentando a tarefa em silêncio ensina mais que uma hora de opinião.

## Números de bolso

| O quê | Valor | Origem |
|---|---|---|
| Contraste de texto | 4,5:1; 3:1 se 24 px, ou 18,5 px em negrito; 7:1 no nível AAA | [norma: 1.4.3 e 1.4.6] |
| Ícone, anel de foco, borda que identifica o controle | 3:1 | [norma: 1.4.11] |
| Alvo do mouse | 24 × 24 px no mínimo, ou espaço equivalente em volta; 32 a 40 é confortável | [norma: 2.5.8] [prática] |
| Alvo do dedo | 48 × 48 dp | [produto: Android] |
| Escala de espaço | 4, 8, 12, 16, 24, 32 | [prática], e a do Call |
| Texto da interface | 14 com entrelinha de 20 no Windows; 16 com 24 no Android | [produto: Microsoft, Material] |
| Menor texto | 12 regular no Windows; 11 só em selo curto | [produto: Microsoft] [nosso] |
| Linha de texto corrido | até cerca de 70 caracteres | [estudo: Nanavati e Bias, 2005] |
| Resposta que parece imediata | 100 ms; até 1 s não quebra o raciocínio; em 10 s a atenção vai embora | [livro: Nielsen, 1993] |
| Animação de interface | 100 a 300 ms | [prática] [produto: Material] |
| Itens na memória de curto prazo | cerca de 4 | [estudo: Cowan, 2001] |

## Medir cores

```bash
python3 scripts/paletas.py medir                      # todas as paletas; sai com erro se alguma reprova
python3 scripts/paletas.py medir grafite-e-brasa      # os números de uma
python3 scripts/paletas.py par "#a3a9b2" "#383a40"    # um par qualquer
python3 scripts/paletas.py previa /tmp/paletas.html   # as paletas numa tela de exemplo
```

Rode a partir da pasta da skill. Só usa a biblioteca padrão do Python.

## Como responder

- Comece pela recomendação, numa frase. Se for gosto, diga que é.
- Ligue à tarefa de quem usa: o que fica mais rápido, mais claro ou menos sujeito a erro.
- Dê o número e a origem quando houver. Não invente porcentagem de "aumento de conversão".
- Mostre: valores de cor, medidas e, quando der, um desenho simples ou captura.
- Diga o que faria mudar de ideia e como testar com pouca gente.
- Mudança de identidade (paleta, fonte, ordem na tela, nomes) é decisão de quem é dono do produto:
  traga de duas a quatro opções com uma recomendação e pergunte.
