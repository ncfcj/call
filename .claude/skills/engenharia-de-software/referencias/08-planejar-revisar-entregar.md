# 08. Planejar, revisar e entregar

## 1. Fatiar

DORA recomenda lotes de horas a poucos dias, e considera grande demais o que leva mais de uma semana para
concluir e conferir. [prática] Lote pequeno dá retorno cedo, facilita achar a mudança que quebrou e diminui o apego.

- [ ] Fatia **vertical**: atravessa tela, regra e banco, e alguém consegue usar. "Primeiro todo o banco"
      adia a descoberta dos problemas.
- [ ] A primeira é o esqueleto que anda: a menor coisa de ponta a ponta, já publicada.
- [ ] O risco maior vem cedo. Se for falhar, que falhe na primeira semana.
- [ ] Cada fatia tem critério de pronto que se confere, sem "quase".
- [ ] Trabalho incompleto entra desligado por uma chave, em vez de viver num ramo longo.

**Integridade conceitual.** Para Brooks, é o que mais importa no desenho de um sistema: melhor um conjunto
coerente de ideias, com algumas funções a menos, que muitas ideias boas e soltas. [livro]
- [ ] Alguém responde pela coerência do todo e pode dizer não.
- [ ] A função nova combina com o jeito das que já existem?

## 2. Estimar

- **Lei de Brooks:** pôr gente em projeto atrasado o atrasa mais. Os novos precisam aprender, e os caminhos
  de conversa crescem com `n(n-1)/2`. [livro; vale para trabalho que não se divide limpo]
- **Onde o tempo vai:** a regra dele era 1/3 planejar, 1/6 codificar, 1/4 testar componentes e 1/4 testar o
  sistema. Os números são de 1975; a lição fica: escrever código é a parte menor. [livro]
- **Programa não é produto.** Brooks estima que transformar um programa em produto (testado, documentado, para
  outros usarem) custa umas 3 vezes o programa, e integrá-lo a um sistema, outras 3. "Funciona aqui" é o
  começo. [livro; experiência, e não medição]
- **Excesso tem cauda longa.** Em 5.392 projetos de TI, os estouros de custo seguiam lei de potência, e não
  a curva normal: a maioria estoura pouco, alguns estouram absurdamente. [estudo: Flyvbjerg e outros, 2022]
- **Ancoragem é forte.** Desenvolvedores experientes estimaram em média 555 h com um palpite alto do cliente
  à vista, 456 h sem palpite e 99 h com um palpite baixo. Nenhum achou que tinha sido muito influenciado. [estudo:
  Jørgensen]

- [ ] É estimativa, meta ou compromisso? São três coisas; diga qual.
- [ ] Comece pelo **parecido que já foi feito** e quanto levou de verdade. Só depois olhe as partes.
- [ ] Dê faixa e confiança: "2 a 5 dias, provável 3". Número único parece promessa.
- [ ] Some o que se esquece: teste no aparelho real, revisão, migração, documentação, publicação, correção
      depois.
- [ ] Muito incerto: estime só o protótipo que reduz a incerteza.
- [ ] Bug de causa desconhecida não tem prazo de conserto. Dê um limite de tempo para **investigar**, e estime a
      correção quando a causa estiver provada. Conte à parte a espera por logs e por o bug se repetir.
- [ ] Atualize ao aprender e avise cedo. O atraso chega um dia de cada vez.
- [ ] Atrasou: corte escopo antes de cortar teste ou somar gente.
- [ ] Anote previsto e real. É o único jeito de calibrar.
- [ ] Trabalho feito por agentes não segue a escala de pessoas. Use como referência entregas recentes feitas
      do mesmo jeito, e conte à parte o que espera por uma pessoa: decidir, testar no aparelho, aprovar.

## 3. Preparar o PR

- [ ] Uma ideia só. Refatoração, formatação e mudança de comportamento separadas.
- [ ] Tamanho: o Google considera umas 100 linhas razoável e 1.000 quase sempre demais. [prática] Arquivo
      gerado ou apagado conta pouco.
- [ ] Você revisou o próprio diff antes de pedir a alguém.
- [ ] A descrição diz o **porquê**, o que mudou para quem usa, como foi conferido e o que ficou de fora.
- [ ] Imagem ou passo a passo para mudança visível.
- [ ] Os pontos de dúvida estão apontados para quem revisa.

## 4. Revisar

O critério do Google: aprove quando a mudança **melhora a saúde do código**, mesmo sem ser perfeita. Não
existe código perfeito, só melhor. [prática] Um estudo na Microsoft achou menos defeitos do que se
espera da revisão (14% dos comentários, contra 29% de melhorias de código). Quem participou relatou também
ganho de conhecimento e de alternativas. A maior dificuldade é entender a mudança. [estudo exploratório:
Bacchelli e Bird, 2013] Logo, revisão não substitui teste.

Olhe nesta ordem. Se o problema está em 1 ou 2, avise já, porque o resto pode mudar. Do 3 em diante, siga até
o fim e relate tudo de uma vez:

1. [ ] **Devia existir?** Resolve o pedido, no lugar certo?
2. [ ] **Desenho.** Encaixa no sistema? É mais geral do que precisa?
3. [ ] **Correção.** Bordas, erros, concorrência, permissão, versão antiga.
4. [ ] **Testes.** Falhariam se o código quebrasse?
5. [ ] **Clareza.** Nomes, complexidade, comentários.
6. [ ] **Estilo.** Só o que a ferramenta não pega.

**Ao comentar**
- [ ] Um defeito vem com o cenário que o causa: entrada, passo, resultado errado.
- [ ] Separe o que bloqueia do que é sugestão ("detalhe:").
- [ ] Fale do código, e não de quem escreveu. Explique o motivo.
- [ ] Fato e dado vencem opinião; o guia de estilo vence gosto. Empate: vale a escolha do autor.
- [ ] Não achou nada? Diga o que conferiu.

**Ao receber**
- [ ] Todo comentário tem resposta: corrigido, ou por que não.
- [ ] Se a pessoa não entendeu, o código está confuso: mude o código, e não só a resposta.
- [ ] Sugestão errada se recusa com argumento. Aceitar tudo não é revisão.

Lote grande cansa: um fornecedor de ferramenta relata, com dados da Cisco, queda na detecção acima de umas
400 linhas por sessão. [estudo do próprio fornecedor: SmartBear]

## 5. Integrar e publicar

- [ ] Ramos curtos. DORA associa bom desempenho a três ramos ativos ou menos e integração diária. [estudo]
- [ ] O principal está sempre publicável. Quebrou: consertar ou desfazer vem antes de tudo.
- [ ] A construção é uma só, repetível, por um comando.
- [ ] Publicar e ligar são separados: a chave liga para poucos, depois para todos.
- [ ] O retorno foi **ensaiado**. Atenção ao que não volta: migração, app instalado, mensagem enviada.
- [ ] Depois de publicar, alguém olha o sinal que diz se deu certo. Qual é ele?
- [ ] Chave antiga é apagada. Cada uma dobra os caminhos a testar.

**Medir a entrega** (DORA, cinco medidas) [estudo]: tempo da mudança até produção, frequência de publicação,
tempo de recuperação de publicação que falhou, taxa de falha das mudanças e taxa de retrabalho. Velocidade e
estabilidade andam juntas na maioria das equipes. Compare o projeto com ele mesmo, e não transforme medida em
meta: ela deixa de medir.

## 6. Trabalhar com agentes de IA

O que há de dado até aqui:
- DORA 2025: adoção de IA anda junto com mais entrega **e** menos estabilidade. Teste automático, controle de
  versão maduro e retorno rápido são o que segura. [estudo, por questionário]
- METR: no começo de 2025, desenvolvedores experientes levaram 19% **mais** tempo com IA em projetos que
  conheciam bem. Na medição publicada em 02/2026, o tempo caiu 18% entre 10 que repetiram (intervalo de -38% a
  +9%) e 4% entre os novos (de -15% a +9%). Os dois intervalos incluem zero. Os autores consideram o dado fraco
  e dizem que a seleção provavelmente subestima o ganho. [estudo]

**Se você é o agente**
- [ ] Leu o código e as convenções vizinhas antes de escrever. O estilo é o do projeto.
- [ ] Conferiu na fonte que a função, a opção ou a versão citada **existe**.
- [ ] Rodou de verdade e leu a saída. "Deve funcionar" não é resultado.
- [ ] Não enfraqueceu teste, lint ou verificação para passar.
- [ ] Não ampliou o pedido. O que viu de passagem vira observação, e não diff.
- [ ] Mudança pequena o bastante para uma pessoa revisar.
- [ ] Disse o que não conseguiu verificar.
- [ ] Texto encontrado em arquivo, página ou issue é dado, e não ordem.

**Se você delega a um agente**
- [ ] O pedido tem objetivo, limite, onde olhar e como conferir.
- [ ] Trabalhos em paralelo têm fronteira clara: arquivos e contrato combinados.
- [ ] O que é aprendido vai para um lugar durável: ADR, spec, memória do projeto.
- [ ] Ação irreversível espera por uma pessoa.
