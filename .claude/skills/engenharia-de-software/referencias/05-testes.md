# 05. Testes

Para decidir o que testar, em que nível, e o que fazer com teste ruim ou instável.

## 1. Para que serve

Teste existe para permitir mudar sem medo. Ele também é o primeiro usuário do código: se é difícil
testar, costuma ser difícil de usar e de mudar. [livro: Pragmatic Programmer]

Khorikov avalia um teste por quatro pilares: [livro]

| Pilar | Pergunta |
|---|---|
| Protege contra regressão | Pega bug de verdade? Quanto código relevante ele exercita? |
| Resiste a refatoração | Passa se só o interior mudar? |
| Retorno rápido | Dá para rodar o tempo todo? |
| Fácil de manter | Dá para ler e preparar sem sofrer? |

O valor é o **produto**: um pilar zerado zera o teste. Resistência a refatoração quase não admite
meio-termo, então não a sacrifique. A troca de verdade é entre proteção e rapidez, e é ela que separa
teste de unidade de teste de ponta a ponta.

## 2. O que testar

- [ ] Regra de negócio, cálculo, máquina de estados e interpretação de formato: muito.
- [ ] Bordas: zero, um, limite, limite mais um, vazio, repetido, fora de ordem, Unicode, virada do dia.
- [ ] Caminhos de erro: queda no meio, prazo estourado, resposta inválida (capítulo 04, seção 5).
- [ ] Permissão: quem **não** pode, não consegue. É o teste que mais falta.
- [ ] Contrato entre partes: mensagem da versão anterior ainda é lida.
- [ ] Todo bug corrigido ganha o teste que o teria pego.
- [ ] Pouco ou nada: repasse simples, código gerado, detalhe da biblioteca.

A regra da Beyoncé, do Google: se você gosta de um comportamento, ponha um teste nele. Se quebrou e
nenhum teste avisou, a falta foi do teste. [prática]

## 3. Em que nível

O Google classifica por **recursos** e não por nome: pequeno (um processo, sem rede, disco ou espera),
médio (uma máquina, só `localhost`) e grande (várias máquinas). A sugestão dele é algo como 80% de
unidade, 15% de integração e 5% de ponta a ponta. É um ponto de partida, não uma lei. [prática]

| Código | Nível que rende mais |
|---|---|
| Muita regra, poucos colaboradores | Unidade, com entrada e saída |
| Pouca regra, muitos colaboradores (rota, casca) | Integração, com o banco de verdade |
| Muita regra **e** muitos colaboradores | Separe os dois primeiro |
| Trivial | Nenhum |
| Fluxo que não pode quebrar (entrar, pagar, ligar) | Poucos de ponta a ponta |

## 4. Teste bem escrito

- [ ] Verifica **comportamento visível** pela interface pública, e não método privado.
- [ ] Um comportamento por teste, e o nome diz a regra: `convite_vencido_e_recusado`.
- [ ] Preparar, agir, verificar, nesta ordem e visíveis.
- [ ] Verifica o **resultado**, e não a sequência de chamadas internas.
- [ ] Tudo que importa para a regra está no próprio teste. Um pouco de repetição é melhor que ajuda
      escondida.
- [ ] Sem `if`, laço ou conta que repita a fórmula do código. O esperado é um valor escrito.
- [ ] A mensagem de falha diz o que se esperava e o que veio.
- [ ] Você viu o teste falhar pelo motivo certo.

**Dublês.** Prefira o objeto real; depois um falso simples que funciona de verdade (memória no lugar do
disco); por último o que verifica chamadas. Reserve este para o efeito que sai do seu controle e que
outros veem: e-mail enviado, mensagem publicada, cobrança. Banco só seu é detalhe interno: use o de
verdade. [livro: Khorikov; prática: Google]

**Teste primeiro?** Vale quando a regra é clara e no conserto de bug. Num estudo com quatro equipes da
Microsoft e da IBM, TDD veio com 40% a 90% menos defeitos antes do lançamento, e com 15% a 35% mais
tempo inicial, este estimado pelas próprias equipes. [estudo; o ganho geral é contestado, capítulo 09]
Para explorar uma ideia, escreva o código solto e depois jogue fora ou teste.

**Além de exemplos**
- **Propriedade:** algo sempre verdade para entradas sorteadas. Ida e volta (`ler(escrever(x)) == x`),
  ordem que não importa, comparação com uma versão lenta e óbvia. Ótimo para formato e protocolo.
- **Entrada malformada (fuzzing):** para tudo que lê byte vindo de fora.
- **Simulação determinística:** relógio e rede controlados pelo teste. O jeito certo de testar perda,
  atraso e reconexão.

## 5. Cobertura e mutação

Cobertura baixa mostra o que não foi testado. Cobertura alta **não** mostra que foi bem testado: num estudo com
cinco programas Java grandes, a relação entre cobertura e capacidade de achar defeitos ficou de baixa a
moderada quando se descontou o tamanho da suíte. [estudo: Inozemtseva e Holmes, 2014]

- [ ] Olhe as linhas descobertas uma a uma; não persiga uma porcentagem.
- [ ] Teste de mutação responde à pergunta certa: se eu estragar esta linha, algum teste reclama? No
      Google, cerca de 70% dos bugs graves estudados tinham uma mutação ligada a eles, que poderia ter
      avisado. [estudo: 2021]
- [ ] Mutante que sobrevive pede uma de três coisas: teste novo, código morto a apagar ou exceção com
      motivo escrito.

## 6. Teste instável

Um estudo examinou 201 correções em projetos Apache e classificou a causa de 161: espera por algo assíncrono
(45%), concorrência (20%) e dependência da ordem entre testes (12%). Em 24% dos casos a
correção mexeu também no **código de produção**. [estudo: Luo e outros, 2014]

- [ ] Não rode de novo até passar. Instável pode ser uma corrida que o usuário também vai encontrar.
- [ ] Repita o teste muitas vezes, isolado e em paralelo, para medir a taxa de falha.
- [ ] Troque `sleep` por espera pela **condição**, com prazo.
- [ ] Injete relógio, semente, porta e diretório. Cada teste cria e limpa o seu estado.
- [ ] Se for preciso tirar do caminho, faça isso às claras: com registro, dono e prazo. Pular em
      silêncio para o CI passar esconde o defeito.

Segundo o Google, perto de 1% de instabilidade os testes começam a perder valor. [prática]

## 7. Teste que atrapalha: apague ou reescreva

- Quebra a cada refatoração sem achar bug.
- Repete a implementação com dublês.
- Verifica texto ou estrutura que ninguém prometeu.
- É lento e cobre o mesmo que outro rápido.
- Ninguém sabe dizer que regra ele protege.
