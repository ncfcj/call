# 08. Texto e confiança

## Texto de tela

- **Verbo que a pessoa usaria.** "Entrar", "Sair", "Silenciar". Sem nome de sistema por dentro.
- **Mesma palavra para a mesma coisa**, em todo lugar. O Call ainda não tem glossário: siga as palavras das telas
  de hoje até a decisão de vocabulário ([16](16-no-call.md)).
- **Curto e completo.** Corte "por favor", "com sucesso", "atenção". Não corte o que diz a consequência.
- **Voz ativa, segunda pessoa:** "Você saiu da chamada".
- **O que importa primeiro:** "Sem conexão. Tentando em 5 s".
- Sem culpa ("você errou") e sem piada em erro.
- Sem "ele ou ela": reescreva. "Ana está digitando", "Quem convidou".
- Plural certo: "1 mensagem", "2 mensagens". Nada de "mensagem(ns)".
- Ponto final em frase; não em rótulo e botão.
- Texto de tela nunca promete o que o app não faz: "excluir" apaga mesmo, "mudo" silencia mesmo.

## Mensagem de erro

Três partes: **o que houve**, **o que isso significa**, **o que fazer**. Perto de onde aconteceu.

| Ruim | Bom |
|---|---|
| Erro 0x80070005 | Não deu para usar o microfone. O Windows bloqueou o acesso. [Abrir a configuração] |
| Campo inválido | A senha precisa de 8 letras ou mais |
| Algo deu errado | A mensagem não foi enviada. Confira a internet e [tente de novo] |
| Falha ao conectar (timeout) | A sala não respondeu. Tentando de novo em 5 s |

O guia do governo britânico manda ser específico, reutilizar as palavras do rótulo, não apagar o que foi
digitado e evitar "por favor", "desculpe", "inválido" e "opa". [produto: GOV.UK] A NN/g soma: não depender só
de cor, não acusar cedo demais, guardar diálogo para erro grave e esconder o código técnico, deixando-o para o
diagnóstico. [produto]

Falha técnica: mostre a frase simples e ponha o detalhe no log, ou num "Copiar detalhes".

## Desfazer, confirmar, impedir

| Consequência | Trate assim |
|---|---|
| Volta fácil | faça na hora, sem perguntar |
| Volta com esforço | faça e ofereça **Desfazer** por alguns segundos |
| Não volta, e afeta pouco | confirme, com o nome da coisa e o verbo no botão |
| Não volta, e afeta muita gente | peça para digitar o nome |
| Nunca deveria acontecer | não ofereça |

"Tem certeza?" com "Sim" e "Não" não protege: a pessoa clica no automático. "Apagar o grupo Turma? As
mensagens de 12 pessoas somem para sempre." com "Apagar grupo" e "Cancelar" informa.

## Primeira vez

- Chegar logo ao que importa. Tutorial de várias telas é pulado.
- Ensine na hora do uso: a tela vazia explica, a dica mostra o atalho.
- Peça permissão no momento em que ela faz sentido, dizendo o motivo.
- Bons padrões valem mais que uma tela de escolhas. A maioria nunca muda a configuração.

## Mudar o que já existe

Quem usa todo dia tem hábito. Mudança de lugar custa mais do que quem mudou imagina.

1. Uma mudança grande por vez, com nota curta de onde foi parar cada coisa.
2. Lançamento aos poucos: você, um grupo pequeno, todos. A Linear fez assim, atrás de uma chave. [produto]
3. Um jeito de voltar, por um tempo.
4. Separe a reclamação da primeira semana (hábito) da que continua (problema). Meça a tarefa, não o humor.

## Confiança e padrões enganosos

Padrão enganoso é desenho que leva a pessoa a fazer o que ela não quer. Uma ontologia recente reúne 65 tipos.
[estudo: Gray et al., 2024] Não faça:

- esconder o sair, o cancelar ou o apagar conta;
- deixar o "não" apagado, ou com frase que humilha ("Não, prefiro ficar mal informado");
- marcar de antemão o que beneficia só o app;
- urgência ou contagem falsa;
- insistir depois do não;
- mudar configuração na atualização sem avisar.

No Brasil, a LGPD pede consentimento livre, informado e inequívoco. [norma: Lei 13.709/2018, art. 5º, XII]
Para dúvida legal, consulte alguém da área.

**Privacidade visível:** num app de voz, a pessoa precisa saber, sem procurar, se está sendo ouvida, vista ou
gravada, e por quem.
