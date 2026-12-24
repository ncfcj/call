# Passo 3: plano e impacto

As marcas entre colchetes apontam para [fontes.md](fontes.md).

- [Por que mudar código que funciona é arriscado](#por-que-mudar-código-que-funciona-é-arriscado)
- [Quem depende do que vai mudar](#quem-depende-do-que-vai-mudar)
- [O que costuma quebrar](#o-que-costuma-quebrar)
- [Mudar em etapas](#mudar-em-etapas)
- [Quando parar e perguntar](#quando-parar-e-perguntar)
- [Modelo de plano](#modelo-de-plano)

## Por que mudar código que funciona é arriscado

Até correção de bug quebra coisa. Num estudo de quatro sistemas operacionais grandes, de 14,8% a 24,4% das correções analisadas de bugs pós-lançamento estavam erradas. Nas de concorrência, 39%. E 27% das correções erradas foram feitas por quem nunca tinha mexido naqueles arquivos [F7]. Um agente está quase sempre nessa última situação, e por isso lê antes de mudar.

Além disso, quem usa o seu código não depende só do que está documentado. Com usuários suficientes, todo comportamento observável vira dependência de alguém: a ordem da lista, o texto do erro, o tempo de resposta [F8].

## Quem depende do que vai mudar

Siga do ponto da mudança para fora:

1. **Chamadas diretas**, pela ferramenta de busca do projeto.
2. **Chamadas indiretas:** quem chama quem chama. Pare quando o efeito deixar de ser visível.
3. **Quem lê o mesmo dado** por outro caminho: tabela, arquivo, cache, evento.
4. **Outros programas:** cliente, servidor, scripts, CI, deploy.
5. **O passado:** versões instaladas que não se atualizaram, dados já gravados, arquivos de configuração antigos.

Ferramenta de busca não vê tudo. Macro, reflexão, texto montado em tempo de execução e chamada por nome escapam. Compile e rode os testes de **todos** os programas que usam a parte mudada.

## O que costuma quebrar

| Você mexe em... | Pode quebrar | Confira |
|---|---|---|
| Assinatura ou valor devolvido | Quem chama e supõe o antigo | Todas as chamadas, incluindo as que ignoram o retorno |
| Campo ou evento de um contrato | Cliente antigo com servidor novo, e o contrário | Um teste que lê o formato antigo |
| Esquema do banco | Dados existentes, a volta para a versão anterior, consultas | Migração numa cópia com dados, e o que acontece se for preciso voltar |
| Valor padrão ou configuração | Quem nunca mexeu nela | O arquivo sem a chave, e com o valor antigo |
| Ordem, tempo ou concorrência | Quem contava com a ordem | O caso com dois ao mesmo tempo, e a reconexão |
| Mensagem de erro ou código | Quem decide pelo texto ou código | Quem compara com ele |
| Dependência | Comportamento, licença, tamanho, plataforma | As notas da versão e o build em todas as plataformas |
| Código "morto" | O caso raro para o qual ele existia | O histórico: por que entrou [F3] |
| Desempenho | Uso em máquina fraca ou rede ruim | Medição antes e depois |

## Mudar em etapas

**Mudança incompatível** (contrato, tabela, função muito usada): faça em três tempos [F9].

1. **Expandir:** o novo entra ao lado do antigo, e os dois funcionam.
2. **Migrar:** quem usa passa para o novo, aos poucos.
3. **Contrair:** o antigo sai, quando ninguém mais usa.

Não deixe a terceira etapa para "um dia". Parar no meio pode ser pior que não ter começado, porque ficam dois caminhos para manter [F9]. Anote a condição de saída ("quando ninguém mais usar a versão X").

**Estrutura atrapalhando:** "torne a mudança fácil (aviso: isso pode ser difícil) e então faça a mudança fácil" [F10]. São dois commits. O primeiro não muda comportamento nenhum e passa nos testes de sempre.

**Tamanho:** mudanças pequenas são revisadas mais rápido e com menos chance de trazer bug. A referência do Google é que cerca de 100 linhas costuma ser razoável e 1000 costuma ser demais, com o sistema funcionando depois de cada uma [F11].

**Código sem teste:** antes de mexer, escreva testes que registram o que ele faz **hoje**, certo ou errado. Eles não dizem que está correto, dizem que não mudou [F12]. Se registrarem um bug, pergunte antes de corrigir junto: alguém pode depender dele.

## Quando parar e perguntar

Pare sempre que:

- algo que funciona hoje vai deixar de funcionar, para qualquer pessoa ou versão;
- um teste existente contradiz o pedido;
- o pedido só cabe se uma regra ou decisão registrada mudar;
- um dado será apagado, convertido com perda ou exposto a mais gente;
- você encontrou um defeito antigo no caminho, e corrigi-lo muda o comportamento.

Exemplo de pergunta completa:

> **O que quebra:** quem ainda usa uma versão do app anterior à 0.23 não consegue mais entrar.
> **Por quê:** esses apps mandam `username` no login, e o pedido é aceitar só `login` (`crates/proto/src/auth.rs:39`).
> **Opções:** A) remover agora, e essas pessoas só voltam depois de atualizar. B) remover quando o servidor já souber avisar "atualize o Call" a quem está numa versão antiga. C) manter os dois.
> **Recomendo B:** até lá custa uma linha, e o corte vem com um aviso claro em vez de um erro sem explicação.

Se ninguém mede quem ainda usa o antigo, diga isso. A falta de medição é parte da pergunta, e registrar o uso pode ser a primeira etapa.

Dê o nome certo ao que é incerto: "vai quebrar" quando você viu, "pode quebrar" quando deduziu.

## Modelo de plano

Para mudança pequena, uma frase basta: "Mudo X em `arquivo`, reaproveitando Y. Z continua igual, coberto pelo teste W."

Para o resto:

```
Objetivo: <o que muda para quem usa>
Fora do escopo: <o que não será feito>
Reaproveito: <o que já existe>
Mudanças, em ordem:
  1. <arquivo ou módulo>: <o quê>      Confere com: <teste ou comando>
  2. ...
Não pode quebrar: <funcionalidades, versões, dados>      Coberto por: <teste, ou "falta criar">
Maior risco: <qual, e como descubro cedo>
Volta: <como desfazer se der errado>
Perguntas abertas: <nenhuma, ou a lista>
```

Comece pela parte mais incerta. Se ela falhar, o resto do plano muda, e é melhor saber antes de escrever o fácil.
