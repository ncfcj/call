# 0004: E-mails pelo Resend, por HTTPS

Status: aceito (26/12/2026)

O Call manda códigos por e-mail no cadastro, na entrada e na senha esquecida. O servidor roda numa internet de
casa, que tem a porta 25 bloqueada e um IP que os provedores de e-mail recusam: um servidor de e-mail próprio não
entregaria.

Usamos o Resend, pela API HTTPS, com o `reqwest` que o servidor já tem. O remetente fica num subdomínio só para
isso (`avisos.callserver.com.br`), para a reputação do envio não se misturar com a do domínio principal.

Não usamos SMTP, que serviria para qualquer serviço: traria uma dependência e a porta 587, para evitar trocar uma
função de `server/src/mail.rs` se um dia mudarmos de serviço.

**O custo:** entrar numa conta nova passa a depender de um serviço de fora. Se ele cair, ninguém entra de novo nem
se cadastra, mas quem já está dentro continua. O plano grátis manda 100 e-mails por dia; os limites do servidor
seguram um abuso antes disso. O Resend vê o endereço e o código de cada pessoa.

**Sem a chave**, o servidor sobe e funciona sem e-mail nem código. É também o jeito de desligar numa emergência.
