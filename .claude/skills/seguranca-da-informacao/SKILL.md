---
name: seguranca-da-informacao
description: Consultar ao desenhar, escrever ou revisar código que receba dado de fora, trate conta, permissão, segredo, arquivo ou dependência, e em dúvidas sobre ataques, vulnerabilidades, criptografia, incidentes e LGPD.
---

# Segurança da informação

Base técnica para construir sistemas difíceis de atacar, no Call, no Nexus ou em outro projeto. Pesquisa de 24/12/2026.
Este arquivo traz o essencial; os capítulos em `referencias/` trazem o ataque, a defesa, o código e as fontes.

Se a pasta `referencias/` não estiver ao lado deste arquivo, leia os capítulos em
`https://raw.githubusercontent.com/ncfcj/call/main/.claude/skills/seguranca-da-informacao/referencias/<arquivo>`.

O objetivo é **defender o que é nosso**. Teste de ataque, só em sistema próprio ou com autorização escrita do dono.

## Como usar

1. Ache o assunto na tabela e **abra o capítulo antes de responder**. O resumo daqui não basta para decidir.
2. Função nova? Faça as quatro perguntas do capítulo 02 **antes** do código. Custa minutos.
3. Revisão? Use o roteiro do capítulo 13: siga o dado de fora até onde ele faz estrago.
4. Versão afetada, CVE, prazo de lei e recomendação de algoritmo mudam. Confira na fonte e dê a data.
5. **Achou uma falha real?** Conte ao dono em particular. Nunca em issue, PR, commit, CHANGELOG ou nesta skill, se o
   repositório for público, antes de a correção estar no ar.

| A pergunta é sobre | Capítulo |
|---|---|
| Princípios, risco, quem ataca, o que proteger primeiro | [01-fundamentos.md](referencias/01-fundamentos.md) |
| Pensar nos ataques antes de escrever: as quatro perguntas, STRIDE, exemplos | [02-modelar-ameacas.md](referencias/02-modelar-ameacas.md) |
| **Que ataque é este e como se defende**: catálogo, OWASP Top 10 e CWE Top 25 | [03-catalogo-de-ataques.md](referencias/03-catalogo-de-ataques.md) |
| Senha, segundo fator, passkey, sessão, token, recuperar conta | [04-identidade-e-sessao.md](referencias/04-identidade-e-sessao.md) |
| Quem pode o quê, API, IDOR, WebSocket, webhook | [05-autorizacao-e-api.md](referencias/05-autorizacao-e-api.md) |
| SQL, comando, caminho, SSRF, desserialização, envio de arquivo | [06-entradas-e-injecao.md](referencias/06-entradas-e-injecao.md) |
| XSS, HTML de usuário, CSRF, CSP, cookies, CORS | [07-web-e-navegador.md](referencias/07-web-e-navegador.md) |
| Cifrar, assinar, guardar chave, TLS, ponta a ponta, pós-quântico | [08-criptografia-e-segredos.md](referencias/08-criptografia-e-segredos.md) |
| O que o Rust impede e o que não impede: `unsafe`, pânico, estouro, FFI, fuzzing | [09-rust-e-memoria.md](referencias/09-rust-e-memoria.md) |
| App de desktop, atualizador, instalador, administrador, controle remoto, golpe | [10-apps-e-atualizacao.md](referencias/10-apps-e-atualizacao.md) |
| Dependência maliciosa, crates.io, npm, o que fazer se uma for atacada | [11-dependencias.md](referencias/11-dependencias.md) |
| Derrubar o serviço: DDoS, pedido caro, memória, UDP | [12-disponibilidade.md](referencias/12-disponibilidade.md) |
| Revisar código, ferramentas, medir gravidade, priorizar correção | [13-revisar-e-testar.md](referencias/13-revisar-e-testar.md) |
| Agentes de IA e injeção de instruções | [14-agentes-de-ia.md](referencias/14-agentes-de-ia.md) |
| Registro, vazamento, resposta, LGPD e ANPD | [15-incidentes-e-lei.md](referencias/15-incidentes-e-lei.md) |
| Casos reais e a lição de cada um | [16-casos.md](referencias/16-casos.md) |
| O que o Call já faz e não pode regredir; cuidado de cada função planejada | [17-no-call.md](referencias/17-no-call.md) |
| Livros, normas, estudos, com o que ler primeiro | [bibliografia.md](referencias/bibliografia.md) |

**Outras skills**, que já tratam da parte delas:

| Assunto | Skill e capítulo |
|---|---|
| Firewall, DDoS de rede, amplificação, VPN, o que expor em casa | `fundamentos-de-rede`, 10 |
| Permissões do Linux, SSH, contêiner, WSL, suspeita de invasão no servidor | `fundamentos-linux`, 07 |
| Esteira, SLSA, SBOM, *pwn request*, cache envenenado, `GITHUB_TOKEN` | `fundamentos-devops`, segurança e Actions |
| Conta e repositório no GitHub, varredura de segredo, Dependabot, atestado | `fundamentos-github`, 08 |
| Cifra da mídia, ponta a ponta em chamada, licença de codec, envio retomável | `transmissao-multimidia`, 11 e 06 |
| Keystore, Keychain, componente exportado, OWASP MAS, lojas | `desenvolvimento-mobile`, comum/05, android/07 e ios/07 |

**Legenda da origem:** **[norma]** OWASP, NIST, RFC, MITRE ou lei · **[estudo]** medição publicada · **[incidente]**
ataque documentado · **[livro]** · **[doc]** fabricante ou projeto · **[conta]** calculado aqui · **[testado]** rodado
nesta pesquisa · **[nosso]** visto no Call · **[prática]** costume da área, sem fonte única. Códigos como N1 e I4 estão
na bibliografia.

## As quinze regras que evitam quase todo estrago

1. **Todo dado de fora é hostil até ser validado**, inclusive o do seu próprio app, de webhook, de arquivo, de nome de
   exibição e de banco que outro sistema escreve.
2. **Interpretar uma vez, na borda, para um tipo que não aceita valor inválido.** Dali para dentro, só o tipo.
3. **Dado nunca vira código.** SQL com parâmetro, processo com lista de argumentos, HTML com escape do framework.
4. **O servidor decide.** Esconder o botão não é permissão. Cada rota confere quem é **e se pode mexer neste objeto**.
5. **Negar por padrão, e falhar fechado.** Erro ao conferir a permissão é "não".
6. **Menor poder, pelo menor tempo.** Vale para usuário, token, contêiner, chave e pessoa.
7. **Não invente criptografia.** Use a biblioteca conhecida, na função de mais alto nível que ela tem.
8. **Senha com Argon2id; token aleatório de 128 bits ou mais, guardado só como hash.**
9. **Segredo não mora no código, no log, na URL nem no app instalado.** Vazou: troque primeiro, limpe depois.
10. **Tudo tem teto:** tamanho, quantidade, tempo, memória e trabalho **simultâneo**.
11. **Dependência é código de estranho com os seus poderes**, e roda já na compilação.
12. **Atualização é execução remota de código com permissão.** O app só roda o que a sua chave assinou.
13. **Uma defesa só é uma defesa que vai falhar.** Pergunte o que segura quando ela cair.
14. **Registre o suficiente para reconstruir o ataque**, sem gravar segredo nem conteúdo.
15. **O conserto que não vem com teste volta a quebrar.** Todo defeito de segurança ganha um teste que o reproduz.

## Números de bolso

| O quê | Valor | Origem |
|---|---|---|
| Senha sozinha, sem segundo fator | mínimo de 15 caracteres; 8 se houver segundo fator | [norma: N6] |
| Senha: o que **não** exigir | símbolo obrigatório, troca periódica | [norma: N6] |
| Argon2id mínimo | 19 MiB, 2 passadas, 1 via | [norma: G1] |
| Tentativas seguidas erradas numa conta | no máximo 100, e pode ser bem menos | [norma: N6] |
| Aleatório de sessão | 128 bits ou mais, do gerador do sistema | [norma: G2] |
| Segundo fator | reduz ~99% do risco de invasão de conta | [estudo: E3] |
| Entrada mais comum nas invasões de 2026 | falha explorada 31%, phishing 16%, credencial 13% | [estudo: E2] |
| Fornecedor envolvido | 48% das invasões | [estudo: E2] |
| Falhas publicadas com exploração vista em 30 dias | ~2,5% a 3% | [norma: N18] |
| Crate malicioso no ar em agosto de 2026 | ~1h30 cada: poucos dias de espera teriam evitado | [incidente: I1] |
| Avisar a ANPD e os titulares | 3 dias úteis, se houver risco ou dano relevante; o dobro para pequeno porte | [norma: B1] |

## Antes de entregar qualquer mudança

- [ ] Que dado novo entra, e onde ele é validado? Tem tamanho máximo?
- [ ] A rota nova confere o dono **do objeto**? Há teste com a conta de outra pessoa recebendo "não encontrado"?
- [ ] Algo novo vai para SQL, processo, caminho de arquivo, URL buscada pelo servidor ou HTML?
- [ ] O que acontece com 1.000 pedidos simultâneos? E com um pedido do maior tamanho?
- [ ] Erro devolve detalhe interno? Log grava token, senha, e-mail ou mensagem?
- [ ] Dependência nova: precisa mesmo? Quem mantém? Roda código na compilação?
- [ ] Sessão, convite ou permissão retirada **para de valer agora**, também no que já está conectado?
- [ ] Se isto for abusado, eu fico sabendo?

## Como responder

- Comece pela recomendação ou pelo veredito, numa frase.
- Diga **quem ataca, por onde e o que ganha**. Sem isso é só regra decorada.
- Dê a gravidade no **nosso** caso: exposto ou não, precisa de conta ou não, o que se perde.
- Proponha a menor correção que fecha a classe inteira do defeito, e o teste que a prova.
- Diga o que foi verificado, o que foi lido e o que é hipótese. "Parece seguro" não é resposta.
- Diga o que sobra de risco depois da correção.
