# 03. Catálogo de ataques

Ache o ataque, entenda em uma linha, vá ao capítulo da defesa. As listas oficiais estão no fim.

## Contra a conta

| Ataque | Como funciona | Defesa principal | Cap. |
|---|---|---|---|
| Força bruta | Tenta muitas senhas numa conta | Limite por conta **e** por origem, Argon2id | 04 |
| Pulverização | Uma senha comum em muitas contas | Lista de senhas proibidas, alerta por volume | 04 |
| Reuso de credencial (*credential stuffing*) | Testa pares vazados de outro site | Segundo fator, lista de senhas vazadas | 04 |
| Phishing | Página falsa pede a senha e o código | Passkey, que não funciona no domínio errado | 04 |
| Intermediário em tempo real (AiTM) | Repassa o login verdadeiro e rouba a **sessão** | Passkey, sessão revogável | 04 |
| Cansaço de aviso (MFA) | Manda pedidos até a pessoa aceitar | Digitar o número mostrado; limite de pedidos | 04 |
| Roubo de sessão por malware | Copia cookies e tokens do PC | Cofre do sistema, validade, renovação com detecção de reuso | 04 |
| Fixação de sessão | Faz a vítima usar uma sessão conhecida | Sessão nova a cada login | 04 |
| Troca de chip (SIM swap) | Assume o número do celular | Não usar SMS como único fator | 04 |
| Recuperação de conta fraca | O "esqueci a senha" é mais fácil que a senha | Token aleatório, curto, de uso único | 04 |
| Descobrir quem tem conta | Mensagem ou tempo diferente | Mesma resposta, mesmo tempo | 04 |

## Contra a permissão e a API

| Ataque | Como funciona | Defesa principal | Cap. |
|---|---|---|---|
| IDOR ou BOLA | Troca o id e vê o objeto de outro | Conferir o dono em toda consulta | 05 |
| Função escondida (BFLA) | Chama a rota de administrador direto | Conferir o papel na rota | 05 |
| Campo a mais (*mass assignment*) | Manda `role: "owner"` no JSON | Tipo de entrada próprio, só com o permitido | 05 |
| Dado a mais na resposta | A API devolve e a tela esconde | Tipo de saída próprio | 05 |
| Corrida (TOCTOU, uso duplo) | Dois pedidos juntos passam na mesma conferência | Transação, restrição única, `UPDATE ... WHERE` | 05 |
| Repetição (*replay*) | Reenvia um pedido válido | Uso único, hora assinada | 05 |
| Abuso da regra de negócio | Usa a função certa do jeito errado | Limites de negócio, modelo de abuso | 02, 05 |
| Sequestro de WebSocket (CSWSH) | Outro site abre o socket com o cookie da vítima | Conferir `Origin`, bilhete de uso único | 05 |

## Contra quem interpreta o dado

| Ataque | Como funciona | Defesa principal | Cap. |
|---|---|---|---|
| Injeção de SQL | Texto vira parte da consulta | Parâmetros | 06 |
| Injeção de comando | Texto vira parte do comando | Sem shell, lista de argumentos | 06 |
| Travessia de caminho | `../../etc/passwd` | Nome gerado pelo servidor | 06 |
| SSRF | Faz o servidor visitar a rede interna | Não buscar URL de usuário; validar o IP e conectar nele | 06 |
| Desserialização insegura | O formato cria objetos e executa código | Formato só de dados, tipos fechados | 06 |
| XXE | XML que lê arquivo local | Entidades externas desligadas | 06 |
| Bomba de descompactação | Arquivo pequeno que cresce | Limite **depois** de abrir | 06 |
| Envio de arquivo perigoso | Guarda algo que será executado | Fora da pasta servida, `attachment` | 06 |
| Injeção em log | Quebra de linha forja registro | Log estruturado | 15 |
| Injeção de modelo (SSTI) | Texto vira modelo de página | Modelo fixo, dado como parâmetro | 06 |
| ReDoS | Expressão regular que explode | Motor de tempo linear (`regex` do Rust) | 12 |

## Contra quem usa

| Ataque | Como funciona | Defesa principal | Cap. |
|---|---|---|---|
| XSS (guardado, refletido, no DOM) | Script do atacante roda na página da vítima | Escape automático, CSP | 07 |
| CSRF | Outro site dispara ação com o cookie da vítima | `SameSite`, `Sec-Fetch-Site`, `Origin` | 07 |
| Clickjacking | A página real fica invisível sob o cursor | `frame-ancestors 'none'` | 07 |
| Redirecionamento aberto | Seu domínio leva ao site falso | Destino de uma lista | 07 |
| Endereço parecido | `caII.app` com i maiúsculo, letras de outro alfabeto | Mostrar o endereço real | 07, 10 |
| Texto invisível ou invertido | Unicode esconde ou inverte (`exe.gpj`) | Filtrar controle bidirecional em nomes | 06 |
| Engenharia social, ClickFix | Convence a **pessoa** a colar um comando ou instalar um "conserto" | Nunca pedir isso no produto; avisar | 10 |
| Golpe do suporte | Pede acesso remoto | Aviso claro, controle visível, corte fácil | 10 |

## Contra o programa e a máquina

| Ataque | Como funciona | Defesa principal | Cap. |
|---|---|---|---|
| Estouro de memória, uso após liberar | Escreve fora do lugar e toma o controle | Rust seguro; fuzzing no `unsafe` e no C | 09 |
| Estouro de inteiro | A conta dá a volta e engana o limite | `checked_*`, `try_from` | 09 |
| DLL plantada | O programa carrega a biblioteca errada | Instalar em pasta protegida, caminho completo | 10 |
| Atualização sequestrada | O servidor de atualização entrega outra coisa | Assinatura conferida no app | 10 |
| Volta de versão (*downgrade*) | Entrega versão antiga, assinada e furada | Recusar versão menor; assinar também a versão | 10 |
| Fuga de contêiner | Sai do contêiner para o servidor | Sem root, sem socket do Docker | Linux 05, 07 |
| Persistência | Deixa um serviço ou tarefa para voltar | Reconstruir do zero | 15 |
| Sequestro de dados (*ransomware*) | Cifra e apaga cópias | Cópia que o servidor não consegue apagar | 15 |

## Contra a rede e a mídia

| Ataque | Como funciona | Defesa principal | Cap. |
|---|---|---|---|
| Intermediário (MITM) | Fica no caminho, lê ou altera | TLS com certificado conferido | 08 |
| Inundação (DDoS) | Enche o enlace ou a CPU | Proxy, não mostrar o IP | 12 |
| Amplificação por UDP | Usa o seu servidor contra outro | Provar o endereço antes de responder muito | 12 |
| Conexão lenta | Segura conexões abertas | Prazos | 12 |
| Tomada de subdomínio | DNS aponta para serviço abandonado | Apagar o registro junto com o serviço | 13 |
| Corrida no início da mídia (DTLS) | `ClientHello` forjado chega antes do real | Só aceitar de endereço já validado pelo ICE | 12 |

## Contra a cadeia

| Ataque | Como funciona | Defesa principal | Cap. |
|---|---|---|---|
| Nome parecido (*typosquatting*) | `proc-macro1` em vez de `proc-macro2` | Ler o diff do lockfile | 11 |
| Mantenedor sequestrado | Versão nova legítima com veneno | Espera de alguns dias | 11 |
| Confusão de dependência | Pacote público com o nome do interno | Registro declarado, escopo | 11 |
| Esteira envenenada | PR, cache ou tag muda o que se publica | Permissão mínima, versão travada | DevOps |
| Injeção de instruções em agente | Texto lido vira ordem para a IA | Limitar o que o agente alcança | 14 |

## OWASP Top 10, edição 2025

[norma: N1] A lista de consciência geral para web.

| | Categoria | Onde aqui |
|---|---|---|
| A01 | Controle de acesso quebrado (agora inclui SSRF) | 05, 06 |
| A02 | Configuração insegura (subiu de 5º) | 07, 13 |
| A03 | Falhas na cadeia de fornecimento (nova, mais ampla) | 11 |
| A04 | Falhas criptográficas | 08 |
| A05 | Injeção | 06, 07 |
| A06 | Projeto inseguro | 02 |
| A07 | Falhas de autenticação | 04 |
| A08 | Falhas de integridade de software ou dado | 10, 11 |
| A09 | Falhas de registro **e alerta** | 15 |
| A10 | Condições excepcionais mal tratadas (nova): erro que abre a porta | 01, 09 |

**API, edição 2023** [norma: N5]: autorização por objeto; autenticação; autorização por campo; consumo sem limite;
autorização por função; fluxo de negócio sem proteção; SSRF; configuração; inventário de rotas; confiar demais em API de
terceiro. Quatro dos dez são permissão ou abuso, que scanner não acha.

## CWE Top 25, edição 2026

[norma: N2, N3] Saiu em dezembro de 2026. Pela primeira vez a conta usa **exploração real** (KEV e EPSS), sobre 81.550
falhas.

| | | | |
|---|---|---|---|
| 1 XSS (79) | 8 Desserialização (502) | 15 Envio perigoso (434) | 22 Autorização incorreta (863) |
| 2 Comando do sistema (78) | 9 Uso após liberar (416) | 16 Estouro no heap (122) | 23 Proteção que falha (693) |
| 3 SQL (89) | 10 Falta de autorização (862) | 17 Autenticação contornada (288) | 24 Comando (77) |
| 4 **Função crítica sem autenticação** (306) | 11 Validação de entrada (20) | 18 Privilégio mal gerido (269) | 25 Inclusão de arquivo em PHP (98) |
| 5 Controle de acesso (284) | 12 Escrita fora do limite (787) | 19 Estouro na pilha (121) | |
| 6 Injeção de código (94) | 13 SSRF (918) | 20 Leitura fora do limite (125) | |
| 7 Travessia de caminho (22) | 14 Autenticação (287) | 21 Exposição de dado (200) | |

O que a mudança ensina: função crítica sem autenticação subiu 17 posições, e CSRF caiu de 3º para 44º. O que se **explora**
é diferente do que se **relata**.

**Cuidado com listas "2026" em blogs.** Nesta pesquisa, um site de notícias publicava como "CWE Top 25 de 2026" uma lista
com ordem e notas que não batem com a do MITRE. Use sempre `cwe.mitre.org`.

**MITRE ATT&CK** [norma: N16] descreve o que o invasor faz **depois** de entrar. Serve para pensar em detecção, não em
código.
