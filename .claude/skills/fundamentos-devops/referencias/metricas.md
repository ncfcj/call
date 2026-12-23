# Métricas de entrega

## As cinco do DORA

Desde 2024 são cinco, em dois grupos. [pesquisa] Quem ainda fala em "quatro chaves" e MTTR usa a versão antiga.

| Grupo | Métrica | Definição |
|---|---|---|
| Vazão | Tempo de entrega da mudança | Do commit no controle de versão até rodar em produção |
| Vazão | Frequência de deploy | Quantos no período, ou o intervalo entre eles |
| Vazão | Tempo de recuperação de deploy que falhou | Do deploy ruim até normalizar |
| Instabilidade | Taxa de falha de mudança | Deploys que exigiram ação imediata ÷ deploys |
| Instabilidade | Taxa de retrabalho | Deploys não planejados, por causa de incidente ÷ deploys |

O que mudou: em 2023 o MTTR (qualquer pane) virou a recuperação de **deploy que falhou**; em 2024 entrou o retrabalho.

Leia em conjunto. Frequência subindo com falha subindo é pressa. Falha zero com um deploy por mês é medo.

## Armadilhas

- **Lei de Goodhart:** medida que vira meta deixa de medir. "Dois deploys por dia" gera deploy vazio.
- Comparar sistemas diferentes. Um servidor e um aplicativo instalado têm ritmos próprios: meça separado.
- Usar para avaliar pessoas.
- Montar um painel caro antes de conversar. O DORA sugere começar pela conversa e pelo teste rápido em dora.dev.
- Média em amostra pequena. Com 5 deploys no mês, um que falhou são 20%. Conte casos e leia cada um.

## Como tirar do GitHub

**Deploys e resultado.** Funciona se cada publicação cria um *deployment* e grava o estado:

```bash
repo=dono/repositorio
gh api "repos/$repo/deployments?environment=producao&per_page=30" --jq '.[] | "\(.id) \(.sha[0:7]) \(.created_at)"' |
while read -r id sha quando; do
  estado=$(gh api "repos/$repo/deployments/$id/statuses" --jq '.[0].state // "sem estado"')
  echo "$quando $sha $estado"
done
```

- **Frequência:** linhas por semana. **Falha:** linhas com `failure`, mais as que precisaram de volta ou correção urgente. O
  GitHub não sabe dessas: marque à mão.
- **Tempo de entrega:** para cada deploy, os commits entre o anterior e ele (`compare/anterior...atual`), e a mediana de
  "hora do deploy − hora do commit". Com *squash*, a hora do commit é a do merge, e o tempo em revisão some. Some a parte do
  PR se quiser o caminho todo.
- **Tempo da CI:** `updated_at − run_started_at` dos runs. Filtre por evento e por sucesso, senão os cancelados puxam para baixo.

Para aplicativo instalado, o deploy é a release, e o usuário só recebe quando atualiza. Meça também a **adoção**: que parte das
pessoas está na versão nova após 1 e 7 dias.

## Outras que ajudam

| Métrica | Mostra |
|---|---|
| Tempo até o primeiro retorno da CI | O quanto se espera para saber que errou |
| Taxa de rodadas da principal verdes na primeira vez | Confiança na suíte |
| Rodadas que passaram só ao repetir | Teste instável |
| Idade dos PRs abertos | Trabalho parado |
| Tempo em fila do runner | Falta de máquina |
| Eficiência do fluxo = tempo ativo ÷ tempo total | Quanto é só espera. Costuma assustar |

**Mapa do fluxo de valor:** pegue uma mudança real e escreva cada etapa com tempo de trabalho e tempo de espera. O maior ganho
quase sempre está numa espera, não em digitar mais rápido.

## Como usar

1. Escolha **uma** dor e a métrica dela.
2. Anote o valor de hoje, com o jeito de calcular.
3. Mude uma coisa. Olhe também a métrica oposta (velocidade com instabilidade).
4. Reveja em semanas, não em dias. Sem efeito, desfaça.

Fontes deste capítulo: [bibliografia](bibliografia.md#cultura-e-pesquisa).
