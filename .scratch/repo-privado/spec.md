# Repositório privado

Status: wontfix (descartada pelo Nilton em 31/12/2026)
Prioridade: baixa (37; nem urgente nem importante) — decisão sua, sem pressa; quebra a atualização do app se for feita sem preparo
Depende de: nada
Bloqueia: nada

## Objetivo

Decidir se o `ncfcj/call` vira privado e, se virar, o que muda antes para nada quebrar: a
atualização do app, o CI, o CodeQL e a proteção da `main`. Termina num ADR com a decisão.

## O que quebra ou muda ao tornar privado

- **Atualização do app.** O desktop busca
  `https://github.com/ncfcj/call/releases/latest/download/latest.json`. No privado, o endereço pede
  login, e quem tem o app instalado para de receber versões novas. O link "Novidades desta
  versão" (a página da tag) também deixa de abrir.
- **Minutos do Actions.** Hoje são ilimitados. No privado, a conta gratuita tem 2.000 min/mês, o
  Pro tem 3.000, e os minutos em Windows contam em dobro.
- **CodeQL.** O `codeql.yml` só roda de graça em repositório público. No privado, precisa do
  GitHub Advanced Security, que é pago.
- **Proteção da `main`.** A exigência do `ci-ok` só vale em repositório privado com o Pro
  (US$ 4/mês) ou acima.

## Medição de 06/12/2026 (últimos 30 dias)

| Workflow | Execuções | Minutos cobrados por execução (média de 8) | Minutos/mês |
| --- | --- | --- | --- |
| CI | 325 | ~17,5 | ~5.700 |
| Release (Windows, conta em dobro) | 25 | ~31 | ~780 |
| CodeQL | 297 | não medido | (não roda no privado sem pagar) |
| **Total sem o CodeQL** | | | **~6.500** |

Com o Pro, faltariam ~3.500 min/mês, uns US$ 20 a 30 por mês a US$ 0,006 a 0,008 o minuto Linux.
Conferir o preço atual na página de preços do GitHub antes de decidir.

## Opções a avaliar

1. **Continuar público.** Custo zero e nada a mudar. Contra: o código fica aberto.
2. **Privado + Pro, com o CI enxugado para caber em 3.000 min:**
   - CI só no `pull_request`, sem rodar de novo no `push` da branch: medir quantas das 325
     execuções são duplicadas;
   - jobs por caminho alterado (`paths`): o `web` só quando a web muda, nada em PR só de docs;
   - supply-chain na rodada semanal, junto com a mutação completa.
3. **Privado + runner na máquina de casa (self-hosted)** para os jobs pesados ou para todos:
   minutos ilimitados e grátis. No privado, só você dispara as execuções, então o risco é baixo.
   Contra: a máquina precisa estar ligada; o Windows do `release.yml` precisaria de um runner
   Windows ou continuaria no GitHub.
4. **Privado sem o CodeQL**, trocando por análise local (clippy pedante, `cargo audit`/`deny`,
   que já rodam no supply-chain) ou pagando o Advanced Security.

## Atualização do app sem as releases públicas

Escolher antes da troca e lançar uma versão com o endereço novo, esperando quem usa atualizar:

- **Repositório público só de releases** (ex.: `ncfcj/call-releases`), com o `release.yml`
  publicando lá. Mudança mínima, mas o instalador continua público (o que já é hoje).
- **O próprio servidor** servindo o `latest.json` e o instalador (assinados com minisign, como
  hoje). Contra: o servidor de casa vira a fonte das atualizações; se cair, ninguém atualiza.
- Quem não atualizar a tempo fica preso na versão antiga até reinstalar à mão.

## Pontos de atenção

- **A ordem importa:** primeiro o app com o endereço novo de atualização; só depois o repositório
  vira privado.
- O `deploy-servidor.yml`: conferir onde roda; se for em máquina do GitHub, também gasta minutos.
- Os segredos do Actions, os PRs, as issues e o histórico continuam iguais.
- Voltar a público depois é possível, mas estrelas e forks perdidos não voltam.

## Plano de decisão

1. Medir quantas execuções do CI são duplicadas (push + PR) e o tempo do CodeQL.
2. Simular o CI enxugado (opção 2) e estimar os minutos/mês.
3. Testar um runner self-hosted num PR de teste, se a opção 3 entrar.
4. Escolher para onde vão as atualizações do app.
5. Registrar a decisão num ADR em `docs/adr/`.
