# Testes no CI/CD

O CI responde uma pergunta: **posso juntar isto sem medo?** A resposta tem de ser rápida, confiável e a mesma no computador de quem escreveu.

## Ordem

Do mais rápido ao mais lento, e o que barra separado do que só informa:

| Etapa | O quê | Barra? |
|---|---|---|
| No computador | `fmt`, `clippy`, testes do crate mexido | |
| No PR, em minutos | Formato, lint, unitários, integração, dependências, mutação das linhas mudadas | **sim** |
| No PR, à parte | Executável de teste, testes só de Windows, APK | não |
| Na `main` | Tudo de novo, no commit que ficou | avisa |
| Agendado | Mutação completa, fuzzing longo, dependências, serviço real | abre issue |
| Na release | Instalar por cima da versão anterior | **sim** |
| Depois do deploy | Fumaça e sonda | volta a versão |

- Rode os jobs em paralelo. Só encadeie quando o seguinte não tem sentido sem o anterior.
- Passou de uns 10 minutos, as pessoas trocam de tarefa. Ache o que mais demora e mova, divida ou acelere **esse**.
- O PR testa o resultado do encontro com a `main` no momento em que rodou. Com muita gente, dois PRs verdes podem quebrar juntos: é o que a fila de merge resolve. Ela precisa do evento `merge_group` no workflow, senão o check obrigatório nunca chega. [oficial]

## O check único

O Call e outros projetos usam um job final (`ci-ok`) como único check obrigatório. Três armadilhas:

1. **Job pulado conta como sucesso** para a proteção de branch. [oficial] Por isso o final usa `if: always()` e confere `needs.x.result == 'success'` um a um. Sem o `always()`, ele próprio seria pulado e o merge passaria.
2. **Workflow pulado por filtro de caminho fica pendente para sempre**, e trava o PR. [oficial] Não ponha `paths:` em workflow obrigatório: filtre dentro, num job.
3. Job novo que não entrou no `needs` **não barra nada**. Confira ao criar um.

```yaml
  ci-ok:
    if: always()
    needs: [lint, test, mutation]
    runs-on: ubuntu-latest
    steps:
      - env:
          RESULTADOS: ${{ join(needs.*.result, ' ') }}
        run: |
          echo "$RESULTADOS"
          for r in $RESULTADOS; do test "$r" = success; done
```

O shell do Actions para no primeiro erro (`bash -e`), então o `test` que falha derruba o passo.

## Etapa de teste bem feita

- [ ] `timeout-minutes` em todo job. O padrão são 6 horas.
- [ ] `concurrency` com `cancel-in-progress` no PR. **Não** cancele deploy no meio.
- [ ] Banco com conferência de saúde antes do primeiro teste.
- [ ] Mesma versão de banco e ferramentas da produção.
- [ ] Cache da compilação, com a chave no `Cargo.lock`. O CI tem de passar também sem o cache.
- [ ] Na falha, o log, a captura e o relatório viram artefato (`if: failure()` ou `always()`).
- [ ] O resumo (`$GITHUB_STEP_SUMMARY`) diz **o que** falhou, sem abrir o log.
- [ ] Todo comando com `|` roda com `pipefail`: use `shell: bash`, ou a falha do primeiro some.
- [ ] Nada de `continue-on-error` em algo que devia barrar.
- [ ] Quem escreve o passo **viu ele falhar** uma vez, de propósito.

Um passo que não acha o que testar passa em silêncio: filtro com nome errado, pasta vazia, `cargo test nome_que_nao_existe` sai com 0. Confira a contagem de testes no log ao criar a etapa.

## Rust no CI

- `cargo test --workspace --locked`. O `--all-targets` **não** roda os doctests: rode `cargo test --doc` à parte.
- **`cargo nextest`** roda cada teste num processo, em paralelo entre executáveis, com prazo por teste e relatório JUnit. Não roda doctest. Em Windows, criar processos custa mais. [oficial] Vale quando há muitos executáveis de teste ou estado global. Meça antes de trocar.
- **`cargo llvm-cov`** mede linha, região e função. Ramo e doctest ainda são experimentais. [oficial] Para barrar, `--fail-under-lines N`, com N perto do valor atual, para impedir a **queda**.
- `RUST_BACKTRACE=1` no ambiente dos testes: na falha rara, é a única pista.
- Teste de Windows precisa de runner Windows. Rode ao menos `cargo check` do alvo em todo PR.

## Segurança do CI

- **PR de fora é código de um estranho.** Use `pull_request`, que não recebe segredos. `pull_request_target` com checkout do PR entrega os segredos a quem o abriu. [oficial]
- **Runner próprio em repositório público:** o GitHub recomenda não usar, porque um PR pode rodar qualquer coisa na sua máquina. [oficial] O Call é público e usa só na `main`, com aprovação para PR de fora: siga o `deploy/runner/LEIA.md` e não afrouxe essa condição. [nosso]
- Actions de terceiros presas pelo SHA completo. [oficial]
- `permissions:` mínimas no topo, e mais só no job que precisa.
- Título de PR, nome de branch e comentário entram por `env:`, nunca direto no `run:`. [oficial]
- Segredo de teste é inventado e não serve em lugar nenhum.

## Verde de mentira

| O CI está verde porque... | Como evitar |
|---|---|
| Os testes não rodaram | Olhar a contagem |
| O job foi pulado | `ci-ok` com `always()` |
| Alguém rodou de novo até passar | Tratar o instável: [instaveis.md](instaveis.md) |
| O teste foi apagado ou ignorado | Revisar as linhas removidas em `tests/` |
| O snapshot foi aceito sem ler | Revisar a diferença como se fosse código |
| Só testou no Linux | Matriz com o sistema em que a pessoa usa |

**A `main` vermelha é a tarefa mais urgente do projeto.** Volte a mudança primeiro, investigue depois.

## Fontes

- Checks obrigatórios: https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/troubleshooting-required-status-checks
- Uso seguro do Actions: https://docs.github.com/en/enterprise-cloud@latest/actions/reference/security/secure-use
- `pull_request_target`: https://docs.github.com/en/actions/reference/security/securely-using-pull_request_target
- Runners próprios: https://docs.github.com/en/actions/how-tos/manage-runners/self-hosted-runners/add-runners
- Um processo por teste: https://nexte.st/docs/design/why-process-per-test/
- Configuração do nextest: https://nexte.st/docs/configuration/reference/
- `cargo-llvm-cov`: https://github.com/taiki-e/cargo-llvm-cov
- Mutação no PR: https://mutants.rs/pr-diff.html
- Os fundamentos de CI/CD e do GitHub ficam nas skills próprias.
