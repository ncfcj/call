# Integração contínua (CI)

**CI é uma prática, não um servidor:** todos juntam o trabalho numa mesma linha principal ao menos uma vez por dia, e cada
integração é verificada por um build automático com testes. [artigo] Um servidor de CI rodando em branches de três
semanas é só teste automático em branch.

Teste rápido de maturidade: (1) todos integram na principal todo dia? (2) cada integração dispara build e testes?
(3) quando quebra, volta a ficar verde em cerca de dez minutos? Três vezes sim é CI.

## Práticas

| Prática | Por quê |
|---|---|
| Tudo no controle de versão: código, esteira, esquema do banco, infraestrutura | Reproduzir qualquer versão |
| Build com um comando | O CI só chama o mesmo comando que você roda |
| Build que se testa | Compilar não prova comportamento |
| Commit na principal todo dia | Conflito cresce com o tempo parado |
| Consertar na hora, em geral revertendo | Principal vermelha para todos |
| Build rápido: meta de 10 minutos | Acima disso, as pessoas mudam de assunto |
| Ambiente parecido com produção | Diferença vira falha surpresa |
| Resultado visível | O que ninguém vê ninguém conserta |

## A esteira em camadas

Ordene por **tempo até o primeiro erro útil**: o barato e provável primeiro.

| Camada | Meta de tempo | Conteúdo | Bloqueia o merge? |
|---|---|---|---|
| 0. Local | segundos | Formato, análise, teste do que mudou | Não |
| 1. Commit | até 10 min | Formato, análise estática, unidade, integração rápida, dependências | Sim |
| 2. Aceitação | até 30 min | Ponta a ponta do essencial, outros sistemas operacionais | Depende |
| 3. Pesada | horas | Mutação completa, carga, *fuzzing*, matriz inteira | Não; abre tarefa se falhar |
| 4. Depois do deploy | segundos | Fumaça, saúde, métricas | Dispara a volta |

A camada 3 só vale se alguém recebe o resultado. Rodada noturna vermelha há um mês é pior que nenhuma: dá a sensação de
cobertura. Escolha dona, aviso e prazo.

Que teste escrever, e quanto, fica na skill de testes.

## Deixar rápido

Meça o tempo **por passo** antes de mexer, e ataque o maior.

1. **Não faça o que não precisa.** Filtre por caminho, cancele CI de commit velho no PR, não repita no push o que o PR já
   provou, se a principal exige a branch atualizada.
2. **Paralelize** jobs independentes. O total passa a ser o do mais lento. Cada job paga de novo a preparação, então dois
   jobs de 1 minuto com 2 de preparação pioram a conta.
3. **Guarde o que é caro de refazer:** dependências pela soma do lockfile. Cache que baixa mais devagar do que recompila
   atrapalha. Compare.
4. **Divida os testes** em fatias equilibradas por tempo, não por quantidade.
5. **Máquina maior** só ajuda no que usa todos os núcleos.

**Conta de fila** (Lei de Little): com 6 jobs de 10 minutos por PR e 30 PRs por dia, são 1.800 minutos de máquina. Num só
runner, 30 horas por dia: a fila nunca esvazia. São precisos ao menos 2, e uns 3 para absorver os picos.

## Teste instável

Teste que passa e falha sem o código mudar (*flaky*) ensina todos a ignorar o vermelho. Com 200 testes falhando 0,1% das
vezes cada, a suíte falha em 1 − 0,999²⁰⁰ ≈ 18% das rodadas.

- Causas comuns, na ordem em que valem procurar: tempo real e `sleep`, ordem e estado compartilhado, concorrência, porta ou
  arquivo fixo, rede externa, aleatoriedade sem semente, fuso.
- Rodar de novo é diagnóstico, não conserto. Se repetir ajudar, **registre** quem precisou.
- Quarentena só com dono e prazo, e o teste segue rodando sem bloquear. No Call, pular teste para ficar verde não é aceito.
- Bug de concorrência no produto parece teste instável. Prove que o defeito é do teste antes de mexer nele.

## O check obrigatório

Exija um só job final, que depende dos outros. Assim dá para criar e renomear jobs sem mexer na proteção da branch. Dois
cuidados: ele precisa rodar mesmo quando outro falha, e precisa **conferir o resultado** de cada um. Modelo em
[Workflows](actions-workflows.md#o-job-que-resume).

**Portão que vale:** determinístico, rápido, com mensagem que diz o que fazer, e sobre algo que já causou problema. Portão que
todo mundo contorna deve ser consertado ou removido. Cobertura serve para achar o que falta testar; como meta, gera
teste sem verificação.

## Principal quebrada

1. Avise. Ninguém integra em cima.
2. Causa óbvia e conserto em minutos? Conserte. Senão, **reverta** e investigue com calma.
3. Se passou no PR e quebrou na principal: dois PRs que conflitam em lógica, teste instável ou algo que só roda ali.
4. Aconteceu duas vezes? Falta um teste no PR.

## Antipadrões

- CI que só funciona no CI: lógica em 200 linhas de YAML. Ponha num script e chame o script.
- "Roda de novo que passa".
- Versão flutuante de ferramenta: ficou vermelho sem ninguém mudar nada. Fixe e deixe um robô atualizar.
- Notificar tudo para todos. Avise quem quebrou, sobre a principal.
- Segredo exigido para testar: PR de fora e do Dependabot sempre falham.

Fontes deste capítulo: [bibliografia](bibliografia.md#integração-entrega-e-ciclo-de-vida).
