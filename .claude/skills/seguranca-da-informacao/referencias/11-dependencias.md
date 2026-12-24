# 11. Dependências

Cada dependência é código de um estranho, com os seus poderes. No Rust ele já roda **na compilação**: `build.rs` e macro
procedural são programas comuns, com rede e disco, na sua máquina e na esteira.

A segurança da esteira (SLSA, atestado, permissões do Actions) está na `fundamentos-devops`. Aqui ficam a escolha, a espera e a
reação.

## O que aconteceu há pouco

| Quando | O quê | O que teria evitado |
|---|---|---|
| 20/08/2026, crates.io | Versões novas de `arrayref`, `internment` e `append-only-vec` puxavam o falso `proc-macro1`, cujo `build.rs` baixava um programa. No ar de 86 a 107 minutos [I1] | Alguns dias de espera; ler o diff do lockfile |
| 05/2026, npm | Pacotes do TanStack publicados pela **esteira verdadeira**, com atestado SLSA válido [I2] | Atestado prova de onde veio, não que é bom |
| 03/2026, npm | `axios`: a conta do mantenedor caiu por engenharia social; ~3 h no ar [I3] | Espera; máquina separada para publicar |
| 09/2025, npm | Shai-Hulud, verme que usa o token roubado para se espalhar [I2] | Token curto; publicação sem token |
| 03/2024, xz | Dois anos ganhando confiança até pôr uma porta dos fundos [I4] | Quase nada barato; achado por medição de lentidão |

**O padrão:** quase todo pacote envenenado é descoberto em **horas**. Quem não atualiza no primeiro dia escapa da maioria.

## Antes de adicionar

- [ ] Dá para fazer com a biblioteca padrão ou com o que já está no projeto?
- [ ] O nome está certo? Compare com o repositório oficial, não com a busca.
- [ ] Quem mantém, há quanto tempo, quantos dependem?
- [ ] `cargo tree -e normal -i nome` e o diff do `Cargo.lock`: quantas vieram junto?
- [ ] Tem `build.rs`, macro procedural, `unsafe`? Para quê?
- [ ] Dá para desligar recursos (`default-features = false`)?
- [ ] Licença permitida, sem aviso aberto no RustSec?

Agente de IA inventa nome de pacote, e há quem registre os nomes inventados. **Confira que existe e é o certo antes de instalar.**

## Travar, esperar, conferir

1. **Lockfile no repositório**, e `--locked` na esteira.
2. **Espera.** Versão nova só depois de ~7 dias; correção de segurança passa na frente. O Cargo ganhou isso no Rust 1.100, desligado
   por padrão: [doc: R6]

   ```toml
   # .cargo/config.toml
   [registry]
   global-min-publish-age = "7 days"
   ```

   No Dependabot, `cooldown`.
3. **`cargo deny check`**: avisos, licenças, origens permitidas, repetidos.
4. **Ler o diff do lockfile no PR.** Crate novo é a informação importante. `cargo vet diff` ou o `diff.rs` mostram o código.
5. `cargo vet` importa auditorias de Google e Mozilla: bom quando há mais gente.
6. Dependência por git: travada por **commit**, não por ramo ou tag.

**Limite dos avisos:** eles cobrem o que já se sabe, e versão maliciosa **apagada** do registro pode não ter aviso. Em agosto o
`cargo audit` ficava calado para as versões removidas. [incidente: I1]

## Isolar a compilação

- Compilar PR de estranho é rodar código de estranho: nunca em máquina com segredo, nem no servidor de casa.
- O passo que assina ou publica não compila. Ele recebe o arquivo pronto.
- Na máquina de quem desenvolve: sem token de longa duração em arquivo; chave SSH com senha ou física; contêiner para testar
  projeto desconhecido.
- Extensão do editor também é dependência, com acesso a tudo.

## Publicar

Publicação confiável por OIDC (*trusted publishing*), sem token guardado; aprovação humana num ambiente protegido; passkey nas
contas.

## Uma dependência nossa foi atacada. E agora?

1. **Usamos a versão?** `git log -p -S'nome' -- Cargo.lock`, em todos os ramos, e o cache dos runners.
2. **Foi compilada?** Se sim, onde: PC, esteira, servidor. `build.rs` malicioso roda em `cargo check` também.
3. Compilou: trate **a máquina** como invadida. Isole-a da rede **antes** de revogar os segredos: há veneno que apaga arquivos
   quando percebe que perdeu o token. [incidente: I2]
4. De outra máquina, troque tudo que ela alcançava: tokens, chaves SSH, sessão do navegador, segredos da esteira, chave de assinar.
5. Fixe a versão boa. Apague `~/.cargo/registry`, `target/` e os caches da esteira.
6. **Saiu release nesse intervalo?** Se sim, é incidente com os usuários: [15](15-incidentes-e-lei.md).
7. Reinstale a máquina. Limpar não dá garantia.
8. Escreva o que aconteceu.

**Não corra para "a versão mais nova".** Em agosto as versões limpas tinham sido retiradas (*yank*) para empurrar as pessoas à
envenenada. [incidente: I1]

## Atualizar rápido e esperar: não é contradição

| Situação | Prazo |
|---|---|
| Falha na lista KEV, e o nosso código é alcançável | hoje |
| Falha grave alcançável pela internet | até 3 dias |
| Falha em algo que não usamos | junto da próxima leva |
| Versão nova sem falha | depois da espera, em grupo |

[prática] Os critérios estão no [13](13-revisar-e-testar.md).

Fontes: I1 a I4, R6, N1 (A03), E2.
