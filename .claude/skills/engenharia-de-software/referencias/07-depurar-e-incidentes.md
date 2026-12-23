# 07. Depurar e aprender com incidentes

## 1. O método

Depurar é ciência: observar, supor, prever, testar. Agans resume em nove regras. [livro]

1. **Entenda o sistema.** Leia a documentação do pedaço, e não só o código.
2. **Faça falhar.** Reproduza do começo, com a falha real.
3. **Pare de pensar e olhe.** Veja a falha acontecer antes de supor. Instrumente.
4. **Divida e conquiste.** Corte o espaço ao meio: antes ou depois daqui?
5. **Mude uma coisa por vez.** Compare com um caso que funciona.
6. **Guarde o rastro.** O que fez, em que ordem, o que aconteceu.
7. **Confira a tomada.** É a versão certa? O arquivo certo? A configuração carregou?
8. **Peça outro olhar.** Conte os sintomas, e não a sua teoria.
9. **Se você não consertou, não está consertado.** Bug que some sozinho volta sozinho.

## 2. Checklist

**Antes de mexer**
- [ ] A mensagem de erro foi lida inteira, com a **primeira** falha e não a última.
- [ ] Está escrito: o esperado, o que ocorreu, desde quando, com quem, com que frequência.
- [ ] A versão que roda é a que se imagina, **em cada ponta**: servidor publicado, app instalado, dependência.
      Correção mergeada não é correção publicada, e publicada não é instalada.
- [ ] O que mudou: código, dado, dependência, sistema, rede, volume, relógio. `git bisect` acha a mudança
      em poucos passos quando há um teste que diz "bom" ou "ruim".
- [ ] A suspeita começa pelo nosso código. Biblioteca e sistema operacional por último, e com prova.

**Investigando**
- [ ] Para cada hipótese: "se for isto, então devo ver ___". Procure o que a **derruba**.
- [ ] Teste primeiro a hipótese mais barata de descartar, e não a mais interessante.
- [ ] Diferença entre a máquina que falha e a que funciona: liste antes de teorizar.
- [ ] Intermitente: registre tudo e procure o que as falhas têm em comum. Hora, carga, ordem, intervalo
      fixo. Intervalo redondo aponta para temporizador.
- [ ] Depois de duas correções sem efeito, pare de corrigir e volte a observar. Desfaça as que não têm efeito
      provado; mantenha a que conserta outro defeito demonstrado, e diga qual é.
- [ ] Se o registro não responde à pergunta, a próxima publicação acrescenta registro, e não palpite.
- [ ] Preso há muito tempo: explique o problema por escrito, do zero.

**Ao corrigir**
- [ ] A causa explica **todos** os sintomas, inclusive o estranho.
- [ ] A correção está na causa, e não no lugar onde doeu. Se for só contenção, diga.
- [ ] Teste que falha sem a correção e passa com ela.
- [ ] O mesmo erro existe em outros lugares? Procure o padrão.
- [ ] Conferido no cenário original, com quem relatou. Até lá, o estado é "esperando confirmação".
- [ ] A instrumentação útil ficou; a provisória saiu.

**O que pedir a quem relatou** (em palavras de quem usa)
- Que horas foi, e quantas vezes? Ao mesmo tempo que outras pessoas?
- O que você estava fazendo, e o que apareceu na tela? Uma foto serve.
- Voltou sozinho ou foi preciso reabrir?
- Qual a versão do app? E o arquivo de log, com o caminho exato de onde pegar.

## 3. Pistas por sintoma

| Sintoma | Comece por |
|---|---|
| Só na máquina de alguém | Versão, configuração, driver, idioma, fuso, permissão, antivírus |
| Só em produção | Volume, concorrência, dado antigo, limite de recurso, proxy no caminho |
| Só às vezes | Corrida, prazo, ordem, cache, rede |
| A cada N segundos exatos | Temporizador, prazo de inatividade, coletor, renovação de token |
| Piora com o tempo | Vazamento, fila que cresce, tabela sem índice, disco |
| Começou "do nada" | Certificado, data, cota, atualização automática, dependência |
| Some ao depurar | Corrida ou otimização. Troque a pausa por registro |
| O teste passa, o app falha | O teste não exercita o caminho real |
| Todo mundo ao mesmo tempo | Infraestrutura ou publicação |

## 4. Durante um incidente

Ordem: **conter, comunicar, depois entender.**

- [ ] Dá para voltar à versão anterior? Voltar primeiro, investigar depois.
- [ ] Antes de reiniciar, guarde logs e estado. O reinício apaga a prova.
- [ ] Uma pessoa coordena, e cada ação é anotada com a hora.
- [ ] Mudança em produção durante o incidente é pequena, uma por vez e reversível.
- [ ] Quem é afetado sabe que alguém está cuidando.

## 5. Depois: análise sem culpados

O livro de SRE do Google parte de que todos agiram de boa-fé com o que sabiam: não se consertam pessoas,
consertam-se sistemas e processos. [prática] Defina **antes** quando escrever: queda visível, qualquer
perda de dado, intervenção manual, demora acima de um limite, falha achada por acaso e não pelo monitor.

```markdown
# O que aconteceu, em uma frase
Impacto: quem, quanto tempo, o que se perdeu
Linha do tempo: hora, fato, como se soube
Causas que contribuíram: técnica, detecção, processo (raramente é uma só)
O que funcionou / onde tivemos sorte
Ações: cada uma com dono e prazo
```

- [ ] "Erro humano" não é causa. Por que o sistema deixou? Por que parecia certo na hora?
- [ ] Pergunte também por que não foi **percebido antes**, e por que demorou a voltar.
- [ ] Ações em ordem de força: tornar impossível, detectar sozinho, avisar, documentar. "Ter mais
      cuidado" não é ação.
- [ ] No máximo três ou quatro ações, cada uma já registrada como tarefa.
