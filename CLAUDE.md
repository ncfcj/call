# Call

MVP de chat de texto e voz estilo Discord, num monorepo Rust. Veja o `docs/desenvolvimento.md` (como rodar, testar e o fluxo de entrega) e o `Plano de MVP.md`.

## Agent skills

### Issue tracker

Issues e specs ficam como arquivos markdown em `.scratch/<feature>/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Os cinco rótulos padrão (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`), registrados numa linha `Status:` de cada issue. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: um `GLOSSARY.md` e `docs/adr/` na raiz. See `docs/agents/domain.md`.

### Onde ficam as skills

As skills ficam em `.claude/skills/` no repositório privado `ncfcj/fundamentals`. No PC, elas estão
ligadas em `~/.claude/skills/`. Onde essa pasta não tiver a skill (threads na nuvem), leia o mesmo
caminho no clone do `ncfcj/fundamentals`. Não copie o conteúdo delas para cá: este repositório é público.

## Antes de mudar código

Vai criar, mudar, corrigir ou remover código? Siga os seis passos da skill
`roteiro-de-desenvolvimento` (`~/.claude/skills/roteiro-de-desenvolvimento/SKILL.md`), na ordem.

## Antes de mudar uma tela

Vai mexer em tela, cor, fonte, ícone, animação ou texto de interface? Consulte a skill
`visual-e-usabilidade` (`~/.claude/skills/visual-e-usabilidade/SKILL.md`) antes de desenhar.

## Antes de dar uma tarefa por terminada

Mudou código? Revise o próprio diff com a skill `refatoracao-e-qualidade`
(`~/.claude/skills/refatoracao-e-qualidade/SKILL.md`) antes de dizer que terminou.

## Busca no código: CodeGraph

Use sempre o CodeGraph para qualquer busca nos arquivos do repositório (símbolos, definições,
quem chama o quê, impacto de uma mudança, estrutura de pastas). Prefira-o ao Grep, ao Glob e ao
`grep`/`find` no shell.

- Pelo MCP: a ferramenta `codegraph_explore`, configurada em `.mcp.json`.
- Pela CLI, quando o MCP não estiver carregado: `codegraph explore <consulta>`,
  `codegraph query <símbolo>`, `codegraph node <símbolo ou arquivo>`, `codegraph callers <símbolo>`,
  `codegraph impact <símbolo>` e `codegraph files`.
- O índice fica em `.codegraph/` (fora do git). O servidor MCP sincroniza sozinho; pela CLI, rode
  `codegraph sync` depois de mudanças grandes.
- Grep só para texto que o índice não cobre: Markdown, `.env`, logs, CSS e mensagens de erro.
- **Obrigatório:** o hook `.claude/hooks/enforce-codegraph.mjs` (registrado em `.claude/settings.json`)
  barra Grep, Glob e `grep`/`rg`/`find`/`Select-String`/`git grep` em código do repositório.
  Passam: arquivos fora do índice, buscas fora do repositório (ex.: `~/.cargo`) e `grep` que só
  filtra a saída de outro comando (`cargo test | grep ...`).

