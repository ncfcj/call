# Testes de integração

O teste de integração confere o **encaixe**: a consulta SQL de verdade, a rota com a autorização, o JSON que o outro lado lê. É onde moram os defeitos que o teste unitário não vê.

Fowler separa dois tipos. [artigo] O **estreito** confere um encaixe só, com o resto trocado por dublê, e roda quase como um unitário. O **largo** sobe todos os serviços. Prefira o estreito, muitos deles, e deixe o largo para poucos caminhos de [ponta a ponta](ponta-a-ponta.md).

## Banco de dados

**Use o banco de verdade, na mesma versão da produção.** SQLite ou uma lista em memória no lugar do Postgres aprova consulta que o Postgres recusa, e não tem as mesmas travas, tipos nem restrições.

Com `#[sqlx::test]`, cada teste ganha um banco próprio, já com as migrações: [oficial]

- Precisa de `DATABASE_URL` com um superusuário: ele cria e apaga os bancos.
- Os testes rodam em paralelo sem se ver. Não é preciso limpar nada.
- Passou, o banco some. **Falhou, ele fica**, para você olhar o que havia dentro. Os que sobraram são apagados na próxima execução.
- `fixtures("usuarios", "canais")` carrega arquivos SQL na ordem dada.

O que só um teste com o banco pega:

- consulta que esquece o `WHERE guild_id` e devolve dado de outro servidor;
- restrição que falta: dois pedidos iguais ao mesmo tempo criam duas linhas;
- transação que deixa metade gravada quando o segundo passo falha;
- migração que não roda sobre **dados que já existem**. O Call tem um exemplo em `server/tests/login_migration.rs`: põe linhas do jeito antigo e aplica a migração. [nosso]

**Prazo:** não espere o tempo passar. Envelheça o dado: `UPDATE ... SET timeout_until = now() - interval '1 second'`, como faz `server/tests/timeout.rs`. [nosso]

## Rota HTTP sem socket

Com `axum`, o `Router` é um `Service`: `app.oneshot(pedido)` passa por rota, camadas, autorização e resposta sem abrir porta. É rápido e não disputa recurso. No Call, use os ajudantes de `server/tests/common/mod.rs`. [nosso]

Para cada rota nova, confira:

- [ ] o caminho feliz, lendo o resultado **por outra rota** ou pelo banco, e não só o código 200;
- [ ] sem sessão (401), sem permissão (403), de outro servidor (404 ou 403, conforme a regra);
- [ ] corpo inválido, grande demais e campo faltando;
- [ ] a mesma chamada duas vezes;
- [ ] quem mais precisa saber: o evento chegou no WebSocket das outras pessoas, e **só** no delas.

## Quando precisa de socket

WebSocket, tempo limite e queda de conexão pedem servidor de verdade. Regras:

- Abra em `127.0.0.1:0` e pergunte a porta que o sistema deu. Porta fixa quebra em paralelo.
- O servidor já escuta quando o `bind` volta. Não durma "para dar tempo de subir".
- Todo `recv` tem prazo, e a mensagem de erro diz **o que se esperava**.
- Encerre a tarefa no fim, ou ela segue falando com o próximo teste.

```rust
use std::time::Duration;
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::{TcpListener, TcpStream}, time::timeout};

async fn eco() -> std::io::Result<()> {
    let ouvinte = TcpListener::bind("127.0.0.1:0").await?;
    let endereco = ouvinte.local_addr()?;
    let servidor = tokio::spawn(async move {
        let (mut s, _) = ouvinte.accept().await?;
        let mut b = [0; 2];
        s.read_exact(&mut b).await?;
        s.write_all(&b).await
    });

    let mut c = TcpStream::connect(endereco).await?;
    c.write_all(b"oi").await?;
    let mut b = [0; 2];
    timeout(Duration::from_secs(3), c.read_exact(&mut b))
        .await
        .expect("o eco devia responder em até 3 s")?;
    assert_eq!(&b, b"oi");
    servidor.await.unwrap()
}
tokio::runtime::Runtime::new().unwrap().block_on(eco()).unwrap();
```

**Provar que algo não acontece** ("a pessoa expulsa não recebe a mensagem") é mais difícil. Dormir 300 ms e não ver nada passa também quando o sistema só está lento. Melhor: mande depois um evento que **deve** chegar pelo mesmo caminho. Se ele chegou e o proibido não veio antes, está provado.

## Serviço dos outros

- Teste o seu cliente contra um **servidor de mentira que obedece ao teste**: responde, cala, recusa, corta no meio. Exemplo: `crates/mobile/tests/gateway.rs`. [nosso]
- O servidor de mentira envelhece. Rode de vez em quando, **fora do que barra o PR**, um teste curto contra o serviço real. [artigo, Fowler]
- Quando os dois lados são seus mas estão em repositórios separados (Call e Nexus), guarde um **contrato**: tipos num crate comum, ou exemplos de mensagem versionados que os dois lados testam. Contrato guiado pelo consumidor quer dizer: quem usa escreve o que precisa, e quem fornece roda isso no próprio CI. [artigo]
- **Compatibilidade:** app antigo com servidor novo. Guarde o JSON da versão anterior como arquivo de teste e confira que ainda é lido, com campo a mais e com campo a menos.

## Velocidade

- Um banco por teste custa pouco. Medir antes de "otimizar" com banco compartilhado: ele traz de volta a dependência de ordem.
- O caro costuma ser o hash de senha e a compilação. O Call já compila o `argon2` otimizado no perfil de desenvolvimento. [nosso]
- Prazos vêm da configuração, para o teste usar 500 ms no lugar de 30 s: `Calls::new(RING_TIMEOUT)`. [nosso]

## Fontes

- `sqlx::test`: https://docs.rs/sqlx/latest/sqlx/attr.test.html
- Integração estreita e larga: https://martinfowler.com/bliki/IntegrationTest.html
- Contrato e pirâmide: https://martinfowler.com/articles/practical-test-pyramid.html
- Serviços remotos em teste: https://www.martinfowler.com/articles/nonDeterminism.html
- *Software Engineering at Google*, capítulo 14: https://abseil.io/resources/swe-book/html/ch14.html
