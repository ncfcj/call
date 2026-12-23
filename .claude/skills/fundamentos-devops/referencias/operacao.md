# Operar: observar, alertar, responder e aprender

## Observabilidade

Monitorar responde perguntas que você já conhecia ("o disco encheu?"). Observabilidade permite perguntar algo novo sem
publicar código ("só quem usa Wi-Fi cai?").

| Sinal | Bom para | Cuidado |
|---|---|---|
| Métrica | Tendência, alerta, barato | Rótulo com valor livre (id de usuário) explode o custo |
| Log | O detalhe de um caso | Estruturado, com id de correlação, sem segredo nem dado pessoal |
| Rastro (*trace*) | Onde o tempo foi entre serviços | Amostragem pode perder o caso raro |
| Perfil | Que função gasta CPU | Veja a skill de Rust |

**Quatro sinais de ouro** (livro de SRE): latência, tráfego, erros e saturação. Meça a latência do erro à parte: erro rápido
melhora a média enquanto o usuário sofre. [livro] Para recurso (CPU, disco, fila), use **USE**: uso, saturação e erros.

- **Percentil, não média.** p50 é o caso comum; p95 e p99 mostram quem sofre. Não se tira média de percentis.
- **Marque os deploys nos gráficos.** "O que mudou?" é a primeira pergunta de quase todo incidente.
- **Monitore de fora também**, de outra rede. Monitor na mesma casa cai junto.
- Uma saúde rasa (o processo responde) serve para reiniciar. Uma funda (banco e dependências) serve para validar o
  deploy. Usar a funda para reiniciar derruba tudo quando o banco pisca.

## SLO e orçamento de erro

- **SLI:** a medida, como razão de eventos bons sobre o total.
- **SLO:** a meta para essa medida. **SLA:** promessa em contrato, com consequência.
- **Orçamento de erro** = 100% − SLO. É o quanto pode falhar no período.

| SLO | Fora do ar em 28 dias |
|---|---|
| 99% | 6 h 43 min |
| 99,5% | 3 h 22 min |
| 99,9% | 40 min |
| 99,99% | 4 min |

Com orçamento sobrando, arrisque mais. Orçamento gasto, pare novidade e cuide de estabilidade, por regra combinada
**antes**. O livro de SRE sugere janela de quatro semanas, no máximo cinco tipos de SLI e começar imperfeito. [livro]

100% é a meta errada: a internet e o aparelho do usuário já falham mais que isso, e o custo cresce a cada nove.

**Para um aplicativo de voz, meça o que se ouve:** entradas em chamada que deram certo, chamadas sem queda, tempo até o
primeiro som, minutos com perda acima de X%. "Servidor no ar" pode dar 100% com todo mundo mudo.

## Alertas

Todo alerta que interrompe precisa ser **urgente, com ação possível e ligado a um sintoma do usuário**. [livro]

| Destino | Exemplo |
|---|---|
| Interromper agora | Ninguém consegue entrar em chamada |
| Tarefa para o dia | Disco enche em 10 dias; certificado vence em 20 |
| Só gráfico | CPU a 85% por 5 minutos |

- Alerta sem ação é apagado ou vira gráfico. Ruído treina a ignorar.
- Avise pela **ausência** também: backup que não rodou, runner que sumiu, servidor que parou de falar.
- Cada alerta aponta para um roteiro (*runbook*): o que significa, como confirmar, o que fazer, como desfazer.
- Teste o caminho até o celular de propósito, uma vez por trimestre.

## Incidente

1. **Perceber e declarar.** Na dúvida, declare. É barato cancelar.
2. **Estancar antes de entender.** Voltar versão, desligar flag, reduzir carga. Guarde logs antes de reiniciar.
3. **Uma pessoa conduz**, outra mexe. Sozinho, alterne de propósito: a cada 15 minutos, pare e escreva o que sabe.
4. **Linha do tempo** com hora e fuso, enquanto acontece.
5. **Avise os afetados:** o que está ruim, desde quando, próxima notícia a que horas.
6. **Encerrar** quando o usuário voltou ao normal, não quando o conserto foi publicado.

Procure a mudança: deploy, configuração, certificado, dependência, volume, provedor. Mude **uma coisa por vez** e anote.

## Postmortem sem culpa

Defina antes quando escrever: usuário afetado acima de um limite, qualquer perda de dado, volta de versão, resolução longa ou
falha que o monitor não viu. [livro]

```markdown
# AAAA-MM-DD: título que diz o efeito
**Efeito:** quem, o quê, por quanto tempo
**Linha do tempo:** começou / percebido / estancado / resolvido
**Como percebemos:** alerta ou usuário?
**Causas que contribuíram:** (no plural)
**O que ajudou, o que atrapalhou, onde demos sorte**
**Ações:** o quê, dono, prazo, link da issue
```

- "Fulano errou" não é causa. Pergunte por que o sistema deixou o erro passar e por que parecia certo na hora.
- Falha complexa tem várias causas. Os "cinco porquês" param numa só; faça também "o que mais precisou dar errado?".
- Prefira ação que **impede** ou **detecta**, nesta ordem, a "ter mais cuidado" e "documentar melhor".
- Ação sem dono e prazo não existe. Postmortem que ninguém revisou também não.

## Trabalho manual repetitivo

*Toil* é manual, repetitivo, automatizável, sem valor duradouro e cresce com o uso. Anote por duas semanas o que foi feito à
mão. Automatize se `tempo por vez × vezes por ano` passa do custo de criar e manter, ou se errar à mão é perigoso.
Escreva o roteiro primeiro: ele já é a metade da automação.

## Capacidade e caos

- Conheça o limite: que recurso acaba primeiro, e com quantos usuários?
- Fila crescendo é o aviso mais cedo. Perto de 100% de uso, a espera dispara, não cresce em linha reta.
- Rejeitar cedo é melhor que atender tudo devagar. Nova tentativa pede espera crescente **e sorteada**.
- Ensaio de falha: desligue o banco, encha o disco, derrube a rede, num horário combinado. Escreva antes o que espera ver.

Fontes deste capítulo: [bibliografia](bibliografia.md#operação).
