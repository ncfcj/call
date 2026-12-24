---
name: testes-de-codigo
description: Consultar ao escrever, revisar ou consertar testes, e ao criar etapa de teste no CI/CD. Análise estática, unitário, integração, ponta a ponta, mutação, propriedade e teste instável.
---

# Testes de código

Pesquisa de 23/12/2026. Este arquivo tem as regras do dia a dia. A teoria, os exemplos e as fontes ficam em `referencias/`: abra só o capítulo do assunto.

Um bom teste **falha quando o comportamento quebra e só então**. Toda regra abaixo serve a isso.

## Qual capítulo abrir

| Você vai... | Leia |
|---|---|
| Decidir o que testar, em que nível e quanto. Testar código antigo | [fundamentos.md](referencias/fundamentos.md) |
| Escolher os casos: bordas, combinações, estados, erros | [casos.md](referencias/casos.md) |
| Escrever ou melhorar um teste unitário | [unitarios.md](referencias/unitarios.md) |
| Trocar uma parte por dublê (*mock*, *fake*) | [dubles.md](referencias/dubles.md) |
| Testar rota, banco, WebSocket ou serviço externo | [integracao.md](referencias/integracao.md) |
| Testar fluxo inteiro, tela, carga ou deploy | [ponta-a-ponta.md](referencias/ponta-a-ponta.md) |
| Testar parser, codec, fila, buffer ou entrada hostil | [propriedades.md](referencias/propriedades.md) |
| Consertar teste instável. Testar tempo, rede ou concorrência | [instaveis.md](referencias/instaveis.md) |
| Configurar lint, dependências ou segurança | [estatica.md](referencias/estatica.md) |
| Ler uma mutação que sobreviveu | [mutacao.md](referencias/mutacao.md) |
| Criar ou mudar uma etapa de teste no CI/CD | [ci.md](referencias/ci.md) |
| Achar onde fica o teste no Call ou no Nexus | [call-e-nexus.md](referencias/call-e-nexus.md) |
| Ir à fonte, ou ver o glossário | [bibliografia.md](referencias/bibliografia.md) |

Cada afirmação técnica traz a origem: **[oficial]** documentação da ferramenta ou norma; **[livro]** e **[artigo]** de autor reconhecido; **[relato]** uma empresa sobre o próprio sistema; **[medido]** rodado por nós; **[nosso]** do Call ou do Nexus. Sem marca é recomendação desta skill.

## Como escrever um teste

1. **Escreva a regra numa frase.** Ela vira o nome: `fila_cheia_solta_o_quadro_mais_velho`.
2. **Ache a resposta certa fora do código:** spec, issue, conta à mão. Nunca copie a saída do programa.
3. **Escolha o menor nível que prova a regra** (tabela abaixo).
4. **Liste os casos:** o comum, cada borda, cada erro, a repetição.
5. **Escreva em três partes:** preparar, agir, conferir. Uma ação por teste.
6. **Veja falhar.** Quebre o código de propósito se o teste nasceu verde.
7. **Rode a vizinhança**, e a mutação das linhas mudadas.

## Que nível usar

| O que quero provar | Nível |
|---|---|
| Que um estado impossível não acontece | O tipo, e o compilador confere |
| Uma regra, um cálculo, uma transição | Unitário |
| Que vale para qualquer entrada | Propriedade |
| Que bytes de fora não derrubam o programa | Fuzzing |
| Consulta, restrição, migração, permissão da rota | Integração, com o banco de verdade |
| Que dois lados se entendem | Contrato, ou tipos compartilhados |
| Atraso, perda, ordem, reconexão | Rede simulada com semente |
| Que o caminho principal funciona montado | Ponta a ponta, poucos |
| Som, imagem, instalação, dois PCs | Roteiro à mão, com o resultado esperado |

## Regras

**O que conferir**
1. Teste o **comportamento** pela interface pública. Renomear algo interno não pode quebrar teste.
2. Confira o resultado ou o estado. Confira a chamada só quando ela é o resultado, como um e-mail enviado.
3. Teste o **erro** com o mesmo cuidado do caminho feliz.
4. Todo defeito corrigido ganha um teste que **falhava antes** da correção.

**Dublês**
5. Use a parte real se ela for rápida e previsível. O banco é sempre o de verdade.
6. Dublê só na fronteira: rede, relógio, aparelho, serviço de fora. Nunca de função nossa para "isolar".

**Confiança**
7. Hora, sorteio e porta entram de fora. Nada de `sleep` para esperar: espere a condição, com prazo e mensagem.
8. Espere o **último** efeito, não o primeiro.
9. Cada teste monta o próprio estado e passa em qualquer ordem.
10. Teste instável é defeito. Ache a causa. Não rode de novo até passar.

**Honestidade**
11. **Nunca** apague, ignore, afrouxe ou reescreva um teste só para o CI ficar verde. Se a regra mudou, diga no PR qual regra e quem decidiu.
12. Se o teste novo falha, suspeite primeiro do código.
13. Diga no PR o que ficou sem teste e por quê.

**Medida**
14. Cobertura mostra o que **falta** testar. Não é nota.
15. Mutação sobrevivente é uma pergunta: falta teste, sobra código ou é equivalente? Verde na mutação não prova que as bordas foram testadas.

## Sintoma e conduta

| Sintoma | Primeira suspeita | Vá para |
|---|---|---|
| Passa aqui, falha no CI | Tempo, ordem, porta, fuso, sistema | [instaveis.md](referencias/instaveis.md) |
| Falha num PR que não mexe naquilo | Teste instável | [instaveis.md](referencias/instaveis.md) |
| Toda refatoração quebra testes | Testes presos à implementação, dublês demais | [unitarios.md](referencias/unitarios.md) |
| Tudo verde e o defeito passou | Dublê diferente do real, ou caso não imaginado | [dubles.md](referencias/dubles.md), [casos.md](referencias/casos.md) |
| Preparar é maior que o teste | A unidade faz coisas demais | [unitarios.md](referencias/unitarios.md) |
| Mutação sobreviveu | Resultado não conferido | [mutacao.md](referencias/mutacao.md) |
| O CI demora | Muito teste grande, ou compilação repetida | [ci.md](referencias/ci.md) |
| CI verde rápido demais | Os testes não rodaram | [ci.md](referencias/ci.md) |

## Revisão dos testes de um PR

- [ ] Se eu desfizer a mudança, algum teste novo falha?
- [ ] O nome diz a regra, e a falha se explica sem abrir o código?
- [ ] Há borda, erro e repetição, e não só o caminho feliz?
- [ ] Permissão: quem **não** pode foi testado?
- [ ] O resultado esperado veio da regra, e não da saída?
- [ ] Algum `sleep`, porta fixa, hora do sistema ou ordem entre testes?
- [ ] Algum teste foi removido, ignorado ou afrouxado? Por quê?
- [ ] O que o CI não alcança (Windows, som, tela, dois PCs) foi conferido ou está dito?

## No Call e no Nexus

- O `ci-ok` do Call exige formato, clippy, testes, dependências e **nenhuma mutação sobrevivente nas linhas mudadas**.
- O `desktop/` fica fora da mutação, e o CI obrigatório roda no Linux. Ponha a decisão em `crates/core` e deixe a tela fina.
- Mudança no comportamento da conexão do Nexus exige teste em `crates/nexus-transporte/tests/contrato.rs`.
- Regras de Rust ficam na skill `rust-performatico`.
