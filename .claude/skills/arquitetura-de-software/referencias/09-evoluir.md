# 9. Evoluir sem parar o sistema

Sumário: [princípios](#princípios) · [expandir e contrair](#expandir-migrar-contrair) ·
[migração de dados](#mover-dados-com-o-sistema-no-ar) · [trocar uma peça](#trocar-uma-peça-inteira) ·
[extrair um serviço](#extrair-um-serviço) · [reescrever](#reescrever-tudo) · [nuvem ou casa](#nuvem-alugada-ou-máquina-própria) ·
[plano](#modelo-de-plano)

## Princípios

- Todo passo deixa o sistema **no ar e utilizável**. Se parar no meio, nada fica quebrado.
- Todo passo tem volta conhecida, até um ponto sem volta **marcado**.
- Mudança de estrutura e mudança de comportamento não vão no mesmo passo.
- Migração que não termina custa mais que a que não começa: são dois sistemas para sempre. Marque a data
  de apagar o antigo.

## Expandir, migrar, contrair

Para qualquer contrato ou esquema com mais de um usuário. [relato: Fowler, ParallelChange]

1. **Expandir:** o novo existe ao lado do velho. Ninguém quebra.
2. **Migrar:** cada usuário passa para o novo, no seu ritmo.
3. **Contrair:** sem ninguém no velho, ele sai.

Com várias instâncias, **duas versões do código usam o mesmo banco** durante o deploy. Com uma só, como no
Call, elas não se sobrepõem, mas a velha pode **voltar** e achar o esquema novo. Nos dois casos, cada migração
precisa servir às duas versões, e a ferramenta de migração precisa deixar a velha subir ([cap. 8](08-escalar-o-call.md),
ponto 1). Lembre também que todo deploy do `server` derruba WebSockets e chamadas por alguns segundos:
"sem parar nada" ainda não existe lá.

| Mudança | Um passo só (quebra) | Em passos |
|---|---|---|
| Renomear coluna | `RENAME` | Veja abaixo |
| Coluna obrigatória | `ADD ... NOT NULL` sem padrão | Criar anulável; o código preenche; completar em lotes; validar a restrição |
| Apagar coluna | `DROP` junto com o código | O código para de usar; **no deploy seguinte**, `DROP` |
| Mudar tipo | `ALTER TYPE` (pode reescrever a tabela) | Coluna nova e o caminho de renomear |

**Renomear uma coluna**, em dois deploys [conta, testado num Postgres 16 com 5 mil linhas]:

1. **Criar e sincronizar.** Coluna nova, cópia dos valores, restrições, e um **gatilho** que iguala as duas em
   todo `INSERT` e `UPDATE`. O código novo usa só a nova. O gatilho é o que segura a volta: a versão antiga
   grava só na velha, e gravar nas duas pelo código não cobriria isso.
2. **Apagar**, dias depois, com a diferença entre as duas conferida em zero e backup feito: gatilho e coluna
   velha. É o ponto sem volta para a versão anterior ao passo 1.

Procure antes os **contratos escondidos**: nome de restrição usado no código para reconhecer erro (no Call,
`users_username_key` em `routes/auth.rs`) e o campo do JSON, que os apps já instalados esperam. Se o motivo
for só estética, mude o nome no código e deixe o banco como está.

No Postgres: `CREATE INDEX CONCURRENTLY` (fora de transação); `ADD CONSTRAINT ... NOT VALID` e depois
`VALIDATE`; `lock_timeout` curto em toda migração, porque um `ALTER` esperando a trava faz fila com todos
atrás dele; e cópia em lotes pequenos com pausa.

## Mover dados com o sistema no ar

O roteiro que Stripe, Notion, Figma e Discord seguiram, com variações [relatos]:

1. **Gravar nos dois**, com o velho como verdade. Falha no novo é registrada, não derruba.
2. **Copiar o passado** em lotes, repetível, sem sobrescrever o que já é mais novo.
3. **Conferir:** contagens, amostras e **leitura sombra**, ou escura (ler dos dois, devolver o velho, registrar a
   diferença). Só siga com zero diferença sem explicação.
4. **Ler do novo**, aos poucos: 1%, 10%, 100%.
5. **Virar a verdade.** Este costuma ser o ponto sem volta. Para poder voltar, grave também do novo para o
   velho por um tempo.
6. **Apagar o velho.**

Gravar nos dois pelo aplicativo tem corrida e perda se ele morrer entre as duas gravações. Prefira outbox ou
replicação lógica quando couber.

A Figma separou o risco em dois: primeiro o roteamento **lógico**, por visões, no mesmo banco; só depois a
mudança **física**. É uma ideia que serve a qualquer migração: prove o caminho antes de mover o dado.

## Trocar uma peça inteira

**Figueira estranguladora** [relato: Fowler]: o novo cresce ao redor do velho e toma um caso de uso por vez.

1. Ponha uma **costura**: interface, proxy ou rota que decide para qual lado vai.
2. Passe para o novo o menor caso real, de ponta a ponta.
3. Compare os dois no mesmo tráfego quando der.
4. Repita. Aceite o código temporário: ele compra segurança. E apague-o no fim.

O Call já fez isto: a interface de conexão isolou a biblioteca WebRTC, um seletor pôs LiveKit e Nexus lado a
lado, o Nexus virou padrão e só então o LiveKit saiu.

## Extrair um serviço

1. Faça dele um **módulo** com uma porta só, ainda no mesmo processo. Se não der, não dará como serviço.
2. Dê a ele as **suas tabelas**; ninguém mais as lê.
3. Troque a chamada interna por uma interface que aceite falha e demora. **Injete falhas** e conserte quem
   chama.
4. Separe o processo e passe o tráfego aos poucos.
5. Separe o banco por último, com o roteiro de dados acima.

Se o passo 3 ficar feio, você acabou de descobrir, barato, que o corte está errado.

## Reescrever tudo

Quase sempre não. O sistema velho guarda regras que ninguém escreveu, e o alvo se move enquanto se reescreve.
Reescrever faz sentido quando a parte é pequena, tem contrato e testes bons, e o motivo é um limite
**provado** da base, não gosto.

## Nuvem, alugada ou máquina própria

| | Casa ou escritório | Servidor alugado (VPS, dedicado) | Nuvem gerenciada |
|---|---|---|---|
| Custo do uso constante | Menor | Baixo e previsível | Maior |
| Saída de dados | O limite da internet local | Muitas vezes inclusa, até um teto | **Cobrada por GB**; decide a conta em mídia |
| Pico imprevisível | Ruim | Ruim | O melhor |
| Energia, rede, hardware | Você | Deles | Deles |
| Banco, backup, troca | Você | Você | Em parte deles |
| Prende | Pouco | Pouco | Depende do que se usa |

- Faça a conta com a **banda**, que é o que pesa em voz e vídeo. Exemplo: 100 Mbps médios por um mês são ~32
  TB. [conta] A US$ 0,05 por GB, preço da Cloudflare para tempo real em 2024, seriam ~US$ 1.600 por mês. Num
  servidor alugado com tráfego incluso, uma fração disso. Confira preços no dia.
- Conte também as **horas de quem opera**: é onde o "barato" costuma sair caro.
- Dá para misturar: controle e banco onde for mais simples, mídia onde a banda é boa.
- Casos existem dos dois lados. Stack Overflow rodou anos em poucas máquinas próprias; a maioria das empresas
  usa nuvem por velocidade e equipe, não por preço. Escolha pelo **seu** formato de carga.

## Modelo de plano

```markdown
# Plano: <de A para B>
Motivo e medida de sucesso:
O que não muda:
Passos: <cada um com: o que muda · como confirmo · como volto>
Ponto sem volta: <qual passo, e o que precisa estar verde antes>
Aborto se: <sinal>
Limpeza: <o que será apagado, e quando>
```
