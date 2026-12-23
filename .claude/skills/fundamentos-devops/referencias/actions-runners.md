# GitHub Actions: runners

O runner é o programa que pega um job e o executa. Ele **busca** trabalho no GitHub por conexão de saída na porta 443, então
não precisa de porta aberta.

## Do GitHub ou próprio?

| | Do GitHub | Próprio (*self-hosted*) |
|---|---|---|
| Máquina | Nova a cada job | A mesma, com restos do job anterior |
| Preço | Grátis em repositório público; por minuto no privado | Máquina, luz e o seu tempo |
| Manutenção | Nenhuma | Sistema, ferramentas, disco, segurança |
| Isolamento | Bom | O job alcança a rede e o que mais houver ali |
| Use quando | Padrão | Hardware especial, rede interna, build enorme com cache local, muitos minutos em repositório privado |

Em repositório **público** com runner padrão não há economia possível: já é grátis. O motivo para um próprio precisa ser outro,
como velocidade ou hardware.

## Runners do GitHub

| Rótulo | Público | Privado | US$/min no privado |
|---|---|---|---|
| `ubuntu-24.04`, `ubuntu-26.04` | 4 CPU, 16 GB | 2 CPU, 8 GB | 0,006 |
| `ubuntu-24.04-arm` | 4 CPU, 16 GB | 2 CPU, 8 GB | 0,005 |
| `ubuntu-slim` | 1 CPU, 5 GB | igual | 0,002 |
| `windows-2025` | 4 CPU, 16 GB | 2 CPU, 8 GB | 0,010 |
| `macos-26` (M1) | 3 CPU, 7 GB | igual | 0,062 |

[oficial, dezembro de 2026] Todos com 14 GB de disco garantidos. Cada job arredonda para o minuto inteiro acima: dez jobs de 10
segundos custam dez minutos. macOS custa cerca de dez vezes o Linux. O plano Free inclui o equivalente a US$ 12 por mês, ou uns
2.000 minutos de Linux.

- `ubuntu-slim` é um contêiner sem Docker, com limite de 15 minutos. Serve para rotular, resumir e chamar API.
- **`-latest` muda sozinho.** O `ubuntu-latest` tinha migração para o 26.04 marcada entre 19/10 e 19/11/2026, e o `windows-latest` ganhou o
  Visual Studio 2026 em junho. [relato] Para builds de release, escreva a versão. Para o resto, `latest` é aceitável, desde que
  uma quebra repentina não surpreenda.
- `sudo` sem senha no Linux e no macOS, administrador no Windows.
- Os IPs são compartilhados e mudam. Não libere firewall por eles.
- O Free roda 20 jobs ao mesmo tempo; o resto espera.
- Runners maiores, com GPU ou IP fixo, só nos planos Team e Enterprise.

## Rótulos e roteamento

```yaml
name: Rótulos
on:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  construir:
    runs-on: [self-hosted, linux, x64]
    timeout-minutes: 30
    steps:
      - run: uname -a
```

- A lista é um **E**: o runner precisa ter todos os rótulos. Todo runner próprio ganha `self-hosted`, sistema e arquitetura.
- Rótulo descreve **capacidade** (`gpu`, `casa`), não nome de máquina.
- Rótulo não é barreira de segurança: qualquer workflow do repositório pode pedi-lo, inclusive o de um PR aprovado.
- Sem runner compatível, o job espera até 24 horas e falha. **Não há plano B automático** para o runner do GitHub. Solução comum:
  uma variável do repositório como chave:

```yaml
name: Com chave
on:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  construir:
    runs-on: ${{ vars.RUNNER_PROPRIO == 'sim' && fromJSON('["self-hosted","Linux"]') || 'ubuntu-24.04' }}
    timeout-minutes: 30
    steps:
      - if: runner.environment == 'github-hosted'
        run: echo "aqui instala o que o runner próprio já tem"
```

- Runner registrado num repositório pessoal serve **só** àquele repositório. Em organização, um runner pode servir vários, com
  grupos para limitar quais.

## Runner próprio com segurança

O GitHub recomenda **não** usar runner próprio em repositório público: quem abre um PR pode rodar código na sua máquina. [oficial] Se
usar mesmo assim, todas estas:

1. Workflow de PR nunca aponta para ele, e os PRs de **todo** colaborador externo exigem aprovação. A aprovação é a barreira real,
   já que um PR pode trocar o `runs-on`. Leia `.github/` antes de aprovar.
2. Usuário próprio, sem `sudo`, sem segredos do servidor na pasta dele.
3. Lembre: **grupo `docker` equivale a root.** Com ele, um job alcança tudo que está na máquina.
4. Produção em outra máquina, se possível. Senão, prioridade menor de CPU e disco, e o risco aceito por escrito.
5. Rede restrita: o job não precisa ver o resto da casa.
6. Nada de segredo de produção em job que roda ali.

**Efêmero** é o padrão certo: `--ephemeral` registra um runner que aceita um job e sai. Só isola de verdade se a **máquina** também for
nova (VM ou contêiner recriado). Runner *just-in-time* faz o mesmo, criado pela API. Para muitos jobs, o *Actions Runner Controller*
cuida disso no Kubernetes, e o *scale set client* fora dele.

## Versão do runner

- Para **registrar**, 2.329.0 ou mais novo. [oficial]
- Para **continuar recebendo jobs**, é preciso acompanhar as versões. O anúncio de junho de 2026 fala em 30 dias; a página de
  referência fala em 63; um teste de setembro mediu cerca de 64. [oficial e relato] **Trate 30 dias como o prazo.**
- Ele se atualiza sozinho quando recebe um job ou em até uma semana. Imagem pronta com a versão antiga, ou `--disableupdate`,
  quebram isso.
- O modo de falhar engana: o runner parece ligado e os jobs ficam na fila. Consulte
  `GET /repos/{dono}/{repo}/actions/runners`, que mostra a versão.
- Sem conexão por mais de 14 dias, o registro é apagado (efêmero: 1 dia). [oficial]
- **Node:** o runner executa actions JavaScript. O Node 20 saiu em 23/09/2026: as que pedem `node20` rodam no 24, com aviso. ARM
  de 32 bits perdeu o suporte. [oficial e relato]

## Manter vivo

| Problema | Prevenção |
|---|---|
| Disco cheio | Limpar `_work` e imagens por agenda; alerta em 80% |
| Resto do job anterior | `actions/checkout` limpa a pasta; o que fica **fora** dela (home, Docker, portas) é por sua conta |
| Nome de contêiner ou porta ocupados | Nome próprio para o CI e limpeza no começo **e** no fim |
| Ferramenta diferente do GitHub | Script de instalação no repositório, igual ao que o workflow pressupõe |
| Parou sem ninguém ver | Alerta por ausência, ou um job diário simples |
| Dois jobs juntos | Um runner faz um job por vez; vários na mesma máquina disputam tudo |

Ganchos úteis: `ACTIONS_RUNNER_HOOK_JOB_STARTED` e `ACTIONS_RUNNER_HOOK_JOB_COMPLETED` apontam para scripts que rodam antes e
depois de cada job. São o lugar da limpeza que nenhum workflow deve esquecer.

Contêiner de serviço (`services`) e action de Docker só funcionam em Linux com Docker.

## Decidir

Some por mês: `minutos por run × runs × preço`. Compare com luz, máquina e **horas suas**. Abaixo de alguns milhares de minutos, o
runner próprio quase nunca compensa por dinheiro. Antes dele, tente: cache melhor, cancelar runs velhos, menos macOS, juntar jobs
curtos.

A cobrança por minuto do runner próprio, anunciada para março de 2026, foi **adiada sem data**. [oficial] Confira antes de
planejar um repositório privado em cima dele.

Fontes deste capítulo: [bibliografia](bibliografia.md#github-actions-runners).
