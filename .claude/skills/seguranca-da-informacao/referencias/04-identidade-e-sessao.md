# 04. Identidade e sessão

Conteúdo: senha · limitar tentativas · segundo fator · recuperar a conta · sessão · renovação · JWT · login de terceiros.

## Senha

O NIST mudou o consenso, e a versão 4 é a definitiva. [norma: N6]

| Faça | Não faça |
|---|---|
| Mínimo de **15** caracteres se a senha é o único fator; **8** se há segundo fator | Exigir maiúscula, número e símbolo |
| Aceitar 64 caracteres ou mais, com espaço e Unicode | Cortar a senha em silêncio |
| Recusar senha comum, vazada ou igual ao nome do serviço e da pessoa | Trocar a cada 90 dias |
| Deixar colar e usar gerenciador | Pergunta secreta e dica |
| Trocar quando houver sinal de vazamento | |

**Guardar.** Argon2id com 19 MiB, 2 passadas e 1 via, ou equivalente: 46 MiB e 1; 12 MiB e 3; 9 MiB e 4; 7 MiB e 5.
[norma: G1] É o padrão do crate `argon2`. [testado]

- O sal é aleatório e vai dentro do texto `$argon2id$...`. Guarde o texto inteiro: ele diz os parâmetros, e dá para subir
  depois, refazendo o hash no próximo login.
- **Pimenta** (segredo fora do banco, aplicado com HMAC) ajuda quando só o banco vaza. Perder a pimenta tranca todos.
- SHA-256 puro, MD5 e SHA-1 são rápidos, logo errados aqui. bcrypt só em legado, e corta em 72 bytes.

**O custo volta contra você.** Cada conferência ocupa 19 MiB. Cem juntas pedem ~1,9 GB. [conta] Limite por origem não resolve,
porque o atacante tem muitas origens: limite também **quantas rodam ao mesmo tempo**.

```rust
static VAGAS: Semaphore = Semaphore::const_new(4); // 4 x 19 MiB = 76 MiB, no máximo

pub async fn confere(senha: String, guardado: String) -> Result<bool, Ocupado> {
    let vaga = timeout(Duration::from_secs(2), VAGAS.acquire()).await;
    let vaga = vaga.map_err(|_| Ocupado)?.map_err(|_| Ocupado)?;
    let conta = spawn_blocking(move || {
        let _vaga = vaga; // só devolve a vaga quando a conta termina
        PasswordHash::new(&guardado).is_ok_and(|hash| {
            Argon2::default().verify_password(senha.as_bytes(), &hash).is_ok()
        })
    });
    conta.await.map_err(|_| Ocupado)
}
```

[testado com `argon2` 0.6 e `tokio` 1: 20 conferências juntas, todas certas, pico do processo de ~100 a 120 MB]. `Ocupado`
vira 503 com `Retry-After`. A vaga vai **para dentro** da tarefa: se a pessoa desistir, a conta continua, e a vaga também.

## Limitar tentativas

| Chave do limite | Segura | Problema |
|---|---|---|
| Por IP | robô simples | muitos IPs; CGNAT junta inocentes. No IPv6, conte por /64 ou maior |
| Por conta | força bruta distribuída | qualquer um tranca o dono fora |
| Global | pulverização | todos sofrem juntos |

Combine: IP com folga; por conta, **atraso crescente** em vez de trancar; alerta no total. O NIST aceita no máximo 100 erros
seguidos por conta. [norma: N6]

O IP só vale se vier de um proxy **seu**: `X-Forwarded-For` é texto que qualquer um escreve. Aceite o cabeçalho apenas se a
conexão veio do proxy e se ele sempre o sobrescreve.

**Não diga quem tem conta.** Mesma mensagem e mesmo tempo para "não existe" e "senha errada": sem usuário, confira contra um
hash fictício. Vale para cadastro e recuperação, dentro do possível.

## Segundo fator

| Fator | Resiste a phishing? | Nota |
|---|---|---|
| **Passkey ou chave física** (WebAuthn) | **Sim**: a chave só responde ao domínio certo | A melhor. Substitui a senha |
| Aplicativo com código (TOTP) | Não: a pessoa digita no site falso | Boa. Guarde a semente cifrada; aceite cada código uma vez |
| Aviso no celular | Só com número para digitar | Sujeito a cansaço |
| Código por e-mail | Não | Vale o que vale o e-mail da pessoa |
| SMS | Não, e o número pode ser tomado | Melhor que nada |

Na medição da Microsoft, ter segundo fator reduziu o risco de invasão em 99,22%, e em 98,56% mesmo com a senha já vazada. O
aplicativo foi melhor que o SMS. [estudo: E3] Isso mede ataque em massa; contra alvo escolhido, só a passkey segura.

- **Código curto pede limite.** Seis dígitos são 1 milhão: 5 tentativas por código, validade de minutos, um código ativo por
  vez, teto por hora. Guarde o código como hash e compare em tempo constante.
- **Códigos de reserva:** 8 a 10, aleatórios, uso único, guardados como hash.
- Peça de novo antes do que é grave: trocar e-mail, senha ou fator, apagar a conta.

## Recuperar a conta

É a porta dos fundos oficial, e vale tanto quanto a senha. [norma: G3]

1. Mesma resposta e mesmo tempo, exista ou não a conta.
2. Token aleatório de 128 bits ou mais, guardado como hash, preso à conta, de uso único, com validade curta (15 a 60 min
   [prática]).
3. Link montado com o endereço **da configuração**, nunca do cabeçalho `Host`.
4. Página com `Referrer-Policy: no-referrer`.
5. Nada muda na conta até o token valer.
6. Depois: encerrar as outras sessões (ou perguntar), avisar por e-mail, e **não** entrar sozinho.
7. A recuperação não pode pular o segundo fator em silêncio.

**Trocar o e-mail:** confirme no novo e avise o antigo, com um jeito de desfazer.

## Sessão

Duas formas, com a mesma pergunta por trás: **como eu cancelo?**

| | Opaca (aleatória, no banco) | Assinada (JWT) |
|---|---|---|
| Revogar | Apaga a linha | Só esperando vencer, ou com lista |
| Custo | Uma consulta | Nenhuma |
| Uso | Sessão longa | Acesso curto, de minutos |

O arranjo comum junta as duas: **acesso** assinado de 5 a 15 min e **renovação** opaca, longa, guardada como hash.

- 128 bits ou mais do gerador do sistema. SHA-256 basta para guardar token **aleatório**: não há o que adivinhar.
- **Nova** sessão a cada login e mudança de poder.
- Encerrar **no servidor**. Apagar o cookie não cancela nada.
- Cookie: `__Host-`, `Secure`, `HttpOnly`, `SameSite` explícito, sem `Domain`. [norma: G2] O `__Host-` exige `Path=/`; se
  você restringe o caminho a `/auth`, use `__Secure-`.
- No navegador, nada de token em `localStorage`. No Windows, Cofre de Credenciais. No celular, Keystore ou Keychain.
- **Duração** é decisão de produto. O NIST usa 30 dias como teto no nível mais simples. [norma: N6] Passar disso é
  aceitável se a pessoa vê e encerra os aparelhos, e se trocar a senha encerra os outros.

**Conexão aberta também é sessão.** Um WebSocket aceito há duas horas não sabe que a sessão foi encerrada, a pessoa expulsa
ou a senha trocada. Ao revogar, **feche as conexões da pessoa**, e reconfira de tempos em tempos (a OWASP cita 30 min
[norma: G5]).

## Renovação com troca de token

Cada uso entrega um token novo e aposenta o velho. Reapresentar um aposentado é sinal de roubo: derrube a família inteira.

A armadilha é a **resposta perdida**: o celular gastou o token e não recebeu o novo. Sem tolerância, o app desloga gente
inocente. Saída: enquanto o sucessor **nunca foi usado**, o anterior ainda serve por uma janela curta. Duas abas ao mesmo
tempo caem no mesmo caso.

## JWT

[norma: N8]

- **Fixe o algoritmo** na conferência. Nunca use o `alg` que veio no token; `none` é recusado.
- Confira assinatura, validade e, se houver mais de um serviço, `iss` e `aud`.
- **Um tipo de token não pode passar por outro.** Chave diferente por uso é a separação mais simples.
- Chave HMAC com 32 bytes aleatórios. Frase escolhida por gente se quebra fora do seu servidor.
- O conteúdo é **legível** por todos. Não ponha segredo nem e-mail.
- `kid`, `jku` e `x5u` são dado de estranho: não viram caminho, SQL nem URL.
- Precisa revogar na hora? Então não é caso de JWT longo.

## Entrar com terceiros (OAuth e OpenID Connect)

- Fluxo de código **com PKCE**, sempre. O implícito acabou.
- `redirect_uri` comparado por igualdade, sem curinga. Confira `state` e `nonce`.
- App instalado: navegador do sistema, nunca janela embutida. Segredo de cliente dentro do app não é segredo.
- A identidade é `iss` + `sub`, **não o e-mail**. Juntar contas pelo e-mail sem ele estar verificado entrega a conta.

## Testes que valem a pena

- Token vencido, de outra chave, de outro tipo e com `alg: none` são recusados.
- Encerrar a sessão derruba o acesso e a conexão aberta.
- Usar o token aposentado depois do sucessor derruba a família.
- O 6º código errado bloqueia, e o código usado não serve de novo.
- Cem logins juntos não passam do teto de memória.

Fontes: N6, N8, N11, G1 a G5, E3.
