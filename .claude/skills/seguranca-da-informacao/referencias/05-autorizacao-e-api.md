# 05. Autorização e API

A falha número 1 da OWASP, em web e em API. Nenhuma ferramenta a encontra sozinha, porque só você sabe quem **deveria** poder.

## As três perguntas de toda rota

1. **Quem é?** Autenticação.
2. **Pode fazer isto?** Papel, função.
3. **Pode fazer isto com este objeto?** A que se esquece.

```rust
// ERRADO: autenticado, mas lê a mensagem de qualquer um
sqlx::query_as("SELECT * FROM messages WHERE id = $1").bind(id)

// CERTO: a consulta só enxerga o que a pessoa pode ver
sqlx::query_as(
    "SELECT m.* FROM messages m
     JOIN guild_members g ON g.guild_id = m.guild_id AND g.user_id = $2
     WHERE m.id = $1",
).bind(id).bind(eu)
```

## Regras de desenho

- **Num lugar só.** Uma função responde "pode?", e rotas, WebSocket e tarefas a chamam. Regra copiada diverge.
- **A prova vira tipo.** A função que confere devolve um `AcessoAoCanal`; quem precisa do canal recebe esse tipo, e não um id.
  Esquecer a conferência passa a não compilar. [livro: L3]
- **Negar por padrão.** Rota nova nasce fechada. `match` sem caso genérico que libera.
- **"Não encontrado" para quem não é membro.** "Proibido" confirma que existe. Use "proibido" para quem já pode ver.
- **O id de quem pede vem da sessão**, nunca do corpo, da URL ou de cabeçalho.
- **Confira no momento do uso.** Token de sala emitido antes da expulsão ainda entra: reconfira na entrada.
- **Tarefa em segundo plano** age em nome de alguém: confira de novo na execução, ou use poder próprio mínimo.
- Papéis: ninguém age sobre si nem sobre quem está acima, nem concede poder que não tem.
- Vários clientes na mesma base: `WHERE dono = $1` em toda consulta. Segurança por linha do Postgres é um bom segundo cinto.

## A matriz de permissão como teste

Escreva a tabela e rode **todas** as células, inclusive as negadas.

| Ação | Dono | Moderador | Membro | De fora | Sem conta | Expulso com token velho |
|---|---|---|---|---|---|---|
| Ler canal | sim | sim | sim | 404 | 401 | 404 |
| Expulsar membro | sim | se ligado | 403 | 404 | 401 | 404 |
| Expulsar o dono | 403 | 403 | 403 | 404 | 401 | 404 |

Uma rota nova sem linha na matriz é um defeito na revisão.

## Entrada e saída com tipos próprios

- **Campo a mais:** o tipo de entrada tem só o que a pessoa pode mandar. Nunca desserialize direto no modelo do banco.
  `#[serde(deny_unknown_fields)]` em pedidos denuncia tentativa, mas quebra cliente mais novo que o servidor: decida.
- **Dado a mais:** o tipo de saída é escrito à mão. `SELECT *` numa resposta vaza a coluna criada mês que vem.
- **Erro:** mensagem e código estáveis para fora; detalhe só no log, com um id que ligue os dois.

## Corridas

Conferir e depois agir são dois momentos, e entre eles cabe outro pedido.

| Caso | Errado | Certo |
|---|---|---|
| Convite de um uso | lê `usos < max`, depois soma | `UPDATE ... SET usos = usos + 1 WHERE codigo = $1 AND usos < max RETURNING` |
| Nome único | `SELECT` antes do `INSERT` | restrição `UNIQUE` e tratar o erro |
| Bilhete de uso único | ler e depois apagar | remover e usar o que foi removido |
| Limite de membros | contar e inserir | trava na linha do servidor, na mesma transação |

Teste com pedidos simultâneos de verdade, não em sequência.

## Limites

Cada rota precisa de resposta para: quantas por minuto, qual o maior corpo, quantos itens por página, quanto custa a mais
cara. Detalhes em [12](12-disponibilidade.md).

- Ação que incomoda outra pessoa tem limite por **quem recebe** também.
- Rota que confirma existência (nome, convite, e-mail) tem limite: serve para varrer.
- Código curto de convite: `56^8` é ~97 trilhões; a 1.000 tentativas por segundo, com 1.000 convites ativos, acha-se um a cada
  ~3 anos. [conta] Com quatro caracteres, a cada ~10 segundos.

## WebSocket

[norma: G5]

- **`Origin` conferido** na abertura: CORS não vale para WebSocket, e sem isso outro site usa o cookie da pessoa.
- Navegador não manda `Authorization` na abertura. Troque a sessão por um **bilhete** aleatório, de uso único e segundos de
  vida. Token longo na URL vai para log.
- **Autorize cada evento**, não só a conexão.
- Tamanho máximo por mensagem (64 KB é a referência), ritmo por **pessoa** e não por conexão, e teto de conexões por pessoa.
- Fila de saída limitada: cliente lento é desligado, não acumula memória.
- Batimento e prazo. Primeira mensagem de autenticação com prazo curto.
- Expulsou, revogou, bloqueou: feche ou retire a inscrição **agora**.

## Webhook e aviso entre serviços

1. Assinatura HMAC do corpo **cru**, conferida antes de interpretar.
2. Comparação em tempo constante.
3. Hora dentro do que é assinado, com janela curta, contra repetição.
4. Processar duas vezes dá o mesmo resultado.
5. Um segredo por sentido, ou um rótulo dentro da assinatura, para um aviso não valer como pedido.

```rust
pub fn confere(chave: &[u8], corpo: &[u8], assinatura: &[u8]) -> bool {
    use hmac::{Hmac, KeyInit, Mac};
    let Ok(mut mac) = Hmac::<sha2::Sha256>::new_from_slice(chave) else { return false };
    mac.update(corpo);
    mac.verify_slice(assinatura).is_ok() // tempo constante; nunca `==`
}
```

## Administração

- Quem é administrador se decide no servidor, por id estável. Nome ou login que alguém pode registrar depois não serve sem
  conferir que a conta já existe.
- Painel interno não vai para a internet. "Só na rede de casa" ainda pede senha se ele **muda** coisas.
- Ação de administrador fica registrada: quem, em quem, quando.
- Rotas velhas também respondem. Liste as rotas e apague as que ninguém usa.

Fontes: N1, N5, G4, G5, L3.
