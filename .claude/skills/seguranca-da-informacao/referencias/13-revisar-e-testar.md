# 13. Revisar, testar e priorizar

## Roteiro de revisão

1. **Mapa** (10 min). Que rotas, mensagens, arquivos e processos a mudança cria? Onde o dado de fora entra?
2. **Siga o dado** da entrada até onde faz estrago: SQL, processo, caminho, URL, HTML, `unsafe`, memória, log.
3. **Siga a permissão.** Para cada ação: quem é, pode isto, pode **este objeto**, e vale agora?
4. **O caminho do erro.** Cada `?`, `unwrap_or`, `ok()` e `let _ =`: falhando ali, libera ou nega? Sobra estado pela metade?
5. **O que não está no diff.** A outra rota que faz a mesma coisa, a conexão já aberta, o app velho, a tarefa agendada.
6. **Abuso.** Pessoa mal-intencionada usando a função do jeito certo.
7. **Volume.** Mil ao mesmo tempo, o maior tamanho.
8. **Classe.** Achou um? Procure os irmãos. Corrija de modo a impedir o próximo (tipo, função única, lint).

### O que procurar no Rust

| Procure | Pergunte |
|---|---|
| `format!` perto de `query`, `Command`, `join`, `Url` | Tem dado de fora? |
| `Path::join`, `File::open`, `remove_` | Quem escolheu o caminho? |
| ` as u`, `as usize` | Trunca? |
| `unwrap`, `expect`, `[i]`, `[a..b]` | O dado é de fora? |
| `with_capacity`, `read_to_end`, `unbounded` | Qual o teto? |
| `==` em token, assinatura, código | Tempo constante? |
| `spawn`, `spawn_blocking` | Quantos ao mesmo tempo? Quem cancela? |
| `danger_`, `insecure`, `skip_verify`, `allow_any` | Por que isto existe? |
| `unsafe` | A justificativa é verdadeira? |
| `info!`, `{:?}` | Imprime segredo, e-mail, mensagem? |

### Achado bem escrito

> **O quê e onde** (`arquivo:linha`) · **quem consegue** e precisa de quê · **passos** para reproduzir · **estrago** · **correção
> menor que fecha a classe** · **teste** · confirmado, lido ou hipótese.

Antes de relatar, **tente derrubar o próprio achado**: há outra camada que impede? O dado chega mesmo ali? Relatório com alarme falso
ensina a ignorar relatório.

## Ferramentas

| Tipo | Ferramenta | Acha | Não acha |
|---|---|---|---|
| Compilador e lints | `clippy`, `-D warnings` | Conversão, `unwrap` | Lógica |
| Análise estática | CodeQL, Semgrep | Injeção, caminho, criptografia fraca | Permissão esquecida |
| Dependências | `cargo deny`, Dependabot | Falha conhecida | A desconhecida |
| Segredos | varredura do GitHub, `gitleaks` | Chave com formato conhecido | Senha comum |
| Memória | Miri, sanitizadores, `cargo fuzz` | `unsafe`, pânico | |
| Dinâmica | OWASP ZAP | Cabeçalho, XSS simples | Regra de negócio |
| Imagem | Trivy, Grype | Pacote do sistema com falha | Se é alcançável |
| Workflow | `zizmor`, `actionlint` | Injeção na esteira | |
| Servidor | `ss -tulpn`, `nmap` no próprio IP, `lynis` | Porta esquecida | |

A melhor ferramenta para autorização é **o teste da matriz** ([05](05-autorizacao-e-api.md)).

## Teste de segurança é teste comum

- **O que não pode** vale tanto quanto o que pode: 401, 403, 404, 413, 429 são casos.
- Todo defeito corrigido ganha teste que falha sem a correção.
- Propriedade: "para qualquer sequência de ações, quem não é membro nunca recebe mensagem".
- Teste de mutação no módulo de permissão: se apagar a conferência e nada falhar, falta teste.

## ASVS: a lista de verificação

[norma: N4] A OWASP publica requisitos verificáveis, versão 5.0.0, em três níveis. O nível 1 é o mínimo; o 2 é o alvo para app com
conta e dado pessoal; o 3 é para o que põe vida ou muito dinheiro em jogo.

Capítulos: V1 codificação e sanitização · V2 validação e regra de negócio · V3 interface web · V4 API · V5 arquivos · V6
autenticação · V7 sessão · V8 autorização · V9 tokens autocontidos · V10 OAuth e OIDC · V11 criptografia · V12 comunicação · V13
configuração · V14 proteção de dados · V15 arquitetura e código · V16 registro e erros · **V17 WebRTC**.

Uso prático: ao criar uma função, leia o capítulo dela no nível 2 e copie para a spec os itens que valem. Cite com versão:
`v5.0.0-6.2.1`. O **WSTG** [norma: N9] diz como testar cada tema.

## Dar gravidade e prioridade

Três números que respondem perguntas diferentes: [norma: N18]

| | Pergunta | Uso |
|---|---|---|
| **KEV** (CISA) | Já é explorada? | Se está aqui, primeiro de todas |
| **EPSS** (FIRST) | Qual a chance em 30 dias? | Ordena o resto |
| **CVSS** | Quão grave **se** for? | Estrago, não chance |

Só ~0,5% das falhas publicadas estão na KEV, e 2,5% a 3% mostram exploração num mês qualquer. [norma: N18] Não multiplique EPSS por
CVSS. Acima dos três está a pergunta que só nós respondemos: **o nosso código chega até a parte com defeito?**

| Nível | Exemplo | Prazo |
|---|---|---|
| Crítico | Sem conta, executa código ou toma contas | agora |
| Alto | Com conta comum, lê ou muda dado alheio; derruba com pouco | dias |
| Médio | Precisa de condição rara ou vaza pouco | próxima versão |
| Baixo | Falta uma camada, sem ataque conhecido | backlog com dono |

[prática]

## Receber relato de fora

- `SECURITY.md` com canal **privado** (no GitHub, *Private vulnerability reporting*), prazo de primeira resposta e promessa de não
  processar quem age de boa-fé.
- Responder, reproduzir, corrigir, publicar, dar crédito. O costume é 90 dias até a divulgação.
- Projeto público: **o commit de correção já conta a falha**. Deixe a release pronta para sair logo depois do merge.
- Relato gerado por IA sem reprodução: peça os passos antes de gastar tempo.

## Configuração, a cada poucos meses

- [ ] Portas abertas vistas **de fora**
- [ ] DNS: registro apontando para serviço que não existe mais
- [ ] Contas com acesso: quem saiu? quem não precisa?
- [ ] Tokens e chaves: dono, validade, uso
- [ ] Cópia de segurança: voltou num teste?
- [ ] Certificado, domínio e chave de assinar: quando vencem?
- [ ] Modo de depuração, usuário padrão, painel exposto

Fontes: N4, N9, N18, L2, L8. Técnica de teste: `testes-de-codigo`.
