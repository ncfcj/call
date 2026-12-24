# 07. Componentes e estados

Uma tela desenhada só com dados bonitos é um quarto da tela.

## Os estados de um controle

| Estado | Sinal | Regra |
|---|---|---|
| Normal | parece clicável | botão com fundo ou contorno; link com cor ou sublinhado |
| Mouse em cima | um degrau de tom | um sinal só; nada se move |
| Pressionado | mais um degrau | aparece na hora |
| Foco do teclado | anel de 2 px, 3:1, por fora | sem animação; nunca removido |
| Selecionado | fundo e peso, ou marca | diferente do mouse em cima |
| Desabilitado | apagado, sem reação | explique **por que**, na dica ou ao lado. Muitas vezes é melhor deixar clicar e dizer o que falta |
| Carregando | texto ou indicador no próprio botão | mantém a largura; não aceita o segundo clique |
| Erro | cor, ícone e palavra | perto do controle |

## Os estados de uma área

| Estado | O que mostrar |
|---|---|
| Carregando | nada até ~300 ms; depois, a forma do que vem ou um indicador com texto |
| Vazio pela primeira vez | o que aparece aqui e a ação que o preenche |
| Vazio por filtro | "Nada com 'xyz'" e um jeito de limpar |
| Parcial | o que já chegou, e que falta mais |
| Erro | o que houve, o que fazer, botão para tentar de novo. Mantenha o que já estava na tela |
| Sem conexão | dado antigo com aviso, em vez de tela em branco |
| Sem permissão | quem pode dar |
| Cheio demais | 200 itens, nome de 32 letras, contagem "99+" |

Teste com nomes curtos, compridos, sem espaço, com emoji e com acento.

## Botões

- **Principal** (cheio, destaque), **neutro** (degrau de tom), **só texto**, **destrutivo**.
- Rótulo com verbo e objeto: "Entrar na sala", "Apagar mensagem". Nunca "OK" para algo que destrói.
- Ordem no diálogo do Windows: ação à esquerda, cancelar à direita. [produto] No Material, a de confirmar é a
  última, à direita. [produto] Siga o sistema onde o app roda, e sempre igual dentro do app.
- Duas ações do mesmo peso, lado a lado, nas duas cores mais fortes da paleta: escolha uma.
- Destrutivo longe do frequente. Vermelho cheio só na hora de confirmar; no menu, basta texto vermelho.

## Campos e formulários

- Rótulo **sempre visível**, acima do campo. O texto de exemplo dentro dele some ao digitar e não substitui o
  rótulo.
- Uma coluna. Largura do campo sugere o tamanho da resposta.
- Peça só o necessário. Marque o opcional, se a maioria for obrigatória.
- Valide ao sair do campo ou ao enviar, não a cada letra. Corrigiu, o erro some na hora.
- O erro não apaga o que a pessoa digitou.
- Senha: mostrar e ocultar, permitir colar, aceitar gerenciador. Bloquear colar costuma reprovar a WCAG
  3.3.8. [norma]
- Código de verificação: aceite colar com espaço, envie sozinho ao completar.
- Enter envia num formulário de um campo. No chat, Enter envia e Shift+Enter quebra a linha.

**Qual controle?**

| Situação | Use |
|---|---|
| Liga e desliga com efeito imediato | interruptor |
| Aceitar algo, ou várias escolhas, com botão de salvar | caixa de seleção |
| Uma entre 2 a 5 | botões de opção ou segmentado, todos à vista |
| Uma entre 6 ou mais | lista que abre; acima de 15, com busca |
| Valor contínuo sentido na hora (volume) | deslizante, com o número e as setas do teclado |
| Número exato | campo de texto |

## Listas

- Linha inteira clicável. Ação secundária aparece com o mouse em cima **e** no botão direito, e tem que existir
  também sem mouse.
- Separe por espaço ou por tom. Linha entre todas as linhas só em tabela densa.
- Seleção, mouse em cima e não lido são três coisas diferentes: três sinais diferentes.
- Nome à esquerda, número à direita, com algarismos de largura igual.

## Menu, dica, diálogo e aviso

| Peça | Para | Não use para |
|---|---|---|
| Menu | ações sobre um item | navegação principal |
| Dica | nome do ícone, atalho, motivo do desabilitado | informação necessária: no toque ela não existe |
| Diálogo | decisão que bloqueia, tarefa curta | avisar que deu certo |
| Painel ou gaveta | detalhe que convive com a tela | confirmação |
| Aviso curto | efeito invisível ("Convite copiado") e falha em segundo plano | algo que já se vê na tela |
| Faixa fixa | estado que dura ("Sem conexão") | evento de um instante |

- **Dica:** apareça depois de 0,5 a 1 s com o mouse, e na hora com o foco. Dica instantânea em toda parte
  pisca enquanto o mouse atravessa a tela. Aceite Esc para fechar. [prática] [norma: 1.4.13]
- **Diálogo:** título que é a pergunta, botões que respondem. Esc e clicar fora cancelam (menos com texto
  digitado). O foco entra nele e volta para onde estava.
- **Aviso curto:** 4 a 6 s, mais se for longo; pausa com o mouse; não cobre o campo de mensagem. Com ação
  dentro, dê mais tempo e outro caminho para ela.
- Diálogo que abre diálogo: repense.

## Escolher o recipiente

A edição pode ser na própria linha? Faça na linha. Precisa ver o contexto? Painel ao lado. É longa e isolada?
Página. O diálogo é a última opção, não a primeira.
